use std::collections::HashMap;
use std::io::Read;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::{json, Map, Value};

use crate::auth::Auth;
use crate::crypto;
use crate::spec;

pub struct HttpResp {
    pub status: u16,
    pub body: String,
    pub location: Option<String>,
}

/// Device specs change rarely; keep a week-long disk cache like the upstream
/// integrations do.
const SPEC_CACHE_TTL: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// A healthy credential is probed at most once a minute. A rejected one is
/// retried quickly so a transient failure or a fresh login shows up without
/// waiting a full minute (or restarting the app).
const AVAILABLE_TTL: Duration = Duration::from_secs(60);
const UNAVAILABLE_TTL: Duration = Duration::from_secs(10);

pub struct Client {
    pub auth: Auth,
    agent: ureq::Agent,
    pub locale: String,
    base_url: String,
    login_url: String,
    service_login_url: String,
    available_cache: Option<(bool, Instant)>,
    pending_login: Option<Value>,
    homes_cache: Option<(Value, Instant)>,
    devices_cache: Option<(Vec<Value>, Instant)>,
    device_cache_ttl: Duration,
    dry_run: bool,
    spec_cache: HashMap<String, Value>,
    spec_cache_dir: Option<PathBuf>,
    pub sleep_time: f64,
}

impl Client {
    pub fn new(path: &str) -> Client {
        let locale = detect_locale();
        let service_login_url = format!(
            "https://account.xiaomi.com/pass/serviceLogin?_json=true&sid=mijia&_locale={locale}"
        );
        let auth = Auth::load(path);
        // Persist specs next to auth.json by default so restarts (and short
        // miot-spec.org outages) do not lose device metadata. `MIJIA_CACHE`
        // can point at another directory.
        let spec_cache_dir = std::env::var_os("MIJIA_CACHE")
            .map(PathBuf::from)
            .or_else(|| {
                auth.path.parent().map(|parent| {
                    let base = if parent.as_os_str().is_empty() {
                        PathBuf::from(".")
                    } else {
                        parent.to_path_buf()
                    };
                    base.join("cache").join("specs")
                })
            });
        Client {
            auth,
            agent: ureq::AgentBuilder::new().redirects(0).build(),
            locale,
            base_url: "https://api.mijia.tech/app".to_string(),
            login_url: "https://account.xiaomi.com/longPolling/loginUrl".to_string(),
            service_login_url,
            available_cache: None,
            pending_login: None,
            homes_cache: None,
            devices_cache: None,
            device_cache_ttl: std::env::var("MIJIA_DEVICE_TTL")
                .ok()
                .and_then(|value| value.parse::<u64>().ok())
                .map(Duration::from_secs)
                .unwrap_or(Duration::from_secs(30)),
            dry_run: env_flag("MIJIA_DRY_RUN"),
            spec_cache: HashMap::new(),
            spec_cache_dir,
            sleep_time: std::env::var("MIJIA_SLEEP")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0.5),
        }
    }

    fn country(&self) -> String {
        self.locale.split('_').nth(1).unwrap_or("CN").to_string()
    }

    fn ua(&mut self) -> String {
        let country = self.country();
        self.auth.user_agent(&country)
    }

    fn cookie_api(&mut self) -> String {
        let device_id = self.auth.device_id();
        let c_user = self.auth.str("cUserId").unwrap_or("").to_string();
        let service_token = self.auth.str("serviceToken").unwrap_or("").to_string();
        let tz = iana_time_zone::get_timezone().unwrap_or_else(|_| "Asia/Shanghai".to_string());
        let tz_offset = timezone_string();
        let (is_daylight, dst_offset) = dst_info();
        format!(
            "cUserId={c_user};yetAnotherServiceToken={service_token};serviceToken={service_token};timezone_id={tz};timezone={tz_offset};is_daylight={is_daylight};dst_offset={dst_offset};channel=MI_APP_STORE;countryCode={country};PassportDeviceId={device_id};locale={locale}",
            country = self.country(),
            locale = self.locale,
        )
    }

    fn cookie_service(&mut self) -> String {
        let device_id = self.auth.device_id();
        let pass_o = self.auth.pass_o();
        let pass_token = self.auth.str("passToken").unwrap_or("").to_string();
        let user_id = self.auth.str("userId").unwrap_or("").to_string();
        let c_user = self.auth.str("cUserId").unwrap_or("").to_string();
        format!(
            "deviceId={device_id};pass_o={pass_o};passToken={pass_token};userId={user_id};cUserId={c_user};uLocale={locale}",
            locale = self.locale,
        )
    }

    pub fn sleep(&self) {
        if self.sleep_time > 0.0 {
            std::thread::sleep(Duration::from_secs_f64(self.sleep_time));
        }
    }

    // ------------------------------------------------------------ http

    fn http(
        &mut self,
        method: &str,
        url: &str,
        headers: &[(String, String)],
        body: Option<&str>,
        timeout: Duration,
    ) -> Result<HttpResp, String> {
        let agent = self.agent.clone();
        let mut req = if method == "POST" {
            agent.post(url)
        } else {
            agent.get(url)
        };
        for (k, v) in headers {
            req = req.set(k, v);
        }
        req = req.timeout(timeout);

        let result = match body {
            Some(b) => req.send_string(b),
            None => req.call(),
        };
        let resp = match result {
            Ok(r) => r,
            Err(ureq::Error::Status(_, r)) => r,
            Err(e) => return Err(format!("HTTP 请求失败: {e}")),
        };

        let status = resp.status();
        let location = resp.header("location").map(|s| s.to_string());
        let cookies: Vec<String> = resp
            .all("set-cookie")
            .into_iter()
            .map(|s| s.to_string())
            .collect();

        let mut buf = Vec::new();
        resp.into_reader()
            .read_to_end(&mut buf)
            .map_err(|e| format!("读取响应失败: {e}"))?;

        for cookie in cookies {
            if let Some((k, v)) = cookie.split_once('=') {
                let v = v.split(';').next().unwrap_or("").trim();
                self.auth.set(k.trim(), Value::String(v.to_string()));
            }
        }

        Ok(HttpResp {
            status,
            body: String::from_utf8_lossy(&buf).to_string(),
            location,
        })
    }

    fn http_get_follow(
        &mut self,
        url: &str,
        headers: &[(String, String)],
        timeout: Duration,
    ) -> Result<HttpResp, String> {
        let mut current = url.to_string();
        for _ in 0..6 {
            let resp = self.http("GET", &current, headers, None, timeout)?;
            if (300..400).contains(&resp.status) {
                if let Some(loc) = resp.location.clone() {
                    current = if loc.starts_with("http") {
                        loc
                    } else {
                        format!("{}{}", origin(&current), loc)
                    };
                    continue;
                }
            }
            return Ok(resp);
        }
        Err("重定向次数过多".to_string())
    }

    fn parse_payload(&self, body: &str, nonce: &str) -> Result<Value, String> {
        if let Ok(v) = serde_json::from_str::<Value>(body) {
            return Ok(v);
        }
        let ssecurity = self.auth.str("ssecurity").unwrap_or("");
        let decrypted = crypto::decrypt(ssecurity, nonce, body)?;
        serde_json::from_str(&decrypted).map_err(|e| format!("响应解析失败: {e}"))
    }

    // ------------------------------------------------------------ auth

    pub fn is_dry_run(&self) -> bool {
        self.dry_run
    }

    pub fn available(&mut self) -> bool {
        for key in ["ua", "ssecurity", "userId", "cUserId", "serviceToken"] {
            if !self.auth.has(key) {
                return false;
            }
        }
        if let Some((value, at)) = self.available_cache {
            let ttl = if value {
                AVAILABLE_TTL
            } else {
                UNAVAILABLE_TTL
            };
            if at.elapsed() < ttl {
                return value;
            }
        }

        let probe = self.check_new_msg(false).map(|_| ());
        let value = resolve_probe(self.available_cache, probe);
        self.available_cache = Some((value, Instant::now()));
        value
    }

    pub fn check_new_msg(&mut self, refresh_token: bool) -> Result<Value, String> {
        let begin_at = chrono::Utc::now().timestamp() - 3600;
        self.request(
            "/v2/message/v2/check_new_msg",
            json!({ "begin_at": begin_at }),
            refresh_token,
        )
    }

    pub fn refresh_token(&mut self) -> Result<(), String> {
        if self.available() {
            return Ok(());
        }
        let location = self.get_location()?;
        if location["code"].as_i64() == Some(0)
            && location["message"].as_str() == Some("刷新Token成功")
        {
            self.auth.save()?;
            self.available_cache = Some((true, Instant::now()));
            Ok(())
        } else {
            Err("刷新Token失败，请重新登录".to_string())
        }
    }

    fn refresh_if_needed(&mut self) -> Result<(), String> {
        if self.available() {
            return Ok(());
        }
        self.refresh_token()?;
        if !self.available() {
            return Err("凭证失效，请重新登录".to_string());
        }
        Ok(())
    }

    pub fn get_location(&mut self) -> Result<Value, String> {
        let ua = self.ua();
        let cookie = self.cookie_service();
        let headers = vec![
            ("User-Agent".to_string(), ua.clone()),
            ("Connection".to_string(), "keep-alive".to_string()),
            ("Accept-Encoding".to_string(), "gzip".to_string()),
            (
                "Content-Type".to_string(),
                "application/x-www-form-urlencoded".to_string(),
            ),
            ("Cookie".to_string(), cookie),
        ];

        let url = self.service_login_url.clone();
        let resp = self.http_get_follow(&url, &headers, Duration::from_secs(30))?;
        let service = parse_service(&resp.body)?;
        let location = service["location"].as_str().unwrap_or("").to_string();
        if location.is_empty() {
            return Err(format!("登录接口返回异常: {}", truncate(&resp.body, 200)));
        }

        if service["code"].as_i64().unwrap_or(0) == 0 {
            let api_cookie = self.cookie_api();
            let api_headers = vec![
                ("User-Agent".to_string(), ua),
                ("Connection".to_string(), "keep-alive".to_string()),
                ("Accept-Encoding".to_string(), "gzip".to_string()),
                (
                    "Content-Type".to_string(),
                    "application/x-www-form-urlencoded".to_string(),
                ),
                ("Cookie".to_string(), api_cookie),
            ];
            let cb = self.http_get_follow(&location, &api_headers, Duration::from_secs(30))?;
            if cb.status == 200 && cb.body.trim() == "ok" {
                if let Some(ssecurity) = service["ssecurity"].as_str() {
                    self.auth.set_str("ssecurity", ssecurity);
                }
                self.auth.save()?;
                return Ok(json!({ "code": 0, "message": "刷新Token成功" }));
            }
        }

        Ok(parse_query(&location))
    }

    pub fn get_qr_login_data(&mut self) -> Result<Value, String> {
        let location = self.get_location()?;
        if location["code"].as_i64() == Some(0)
            && location["message"].as_str() == Some("刷新Token成功")
        {
            return Ok(json!({ "refreshed": true }));
        }

        let mut pairs: Vec<(String, String)> = location
            .as_object()
            .map(|m| {
                m.iter()
                    .map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string()))
                    .collect()
            })
            .unwrap_or_default();
        pairs.push(("theme".to_string(), "".to_string()));
        pairs.push(("bizDeviceType".to_string(), "".to_string()));
        pairs.push(("_hasLogo".to_string(), "false".to_string()));
        pairs.push(("_qrsize".to_string(), "240".to_string()));
        pairs.push((
            "_dc".to_string(),
            chrono::Utc::now().timestamp_millis().to_string(),
        ));

        let url = format!("{}?{}", self.login_url, crypto::form_encode(&pairs));
        let ua = self.ua();
        let headers = vec![
            ("User-Agent".to_string(), ua),
            ("Accept-Encoding".to_string(), "gzip".to_string()),
            (
                "Content-Type".to_string(),
                "application/x-www-form-urlencoded".to_string(),
            ),
            ("Connection".to_string(), "keep-alive".to_string()),
        ];
        let resp = self.http("GET", &url, &headers, None, Duration::from_secs(30))?;
        if resp.status != 200 {
            return Err(format!("获取二维码失败: HTTP {}", resp.status));
        }
        let data = parse_service(&resp.body)?;
        if data["code"].as_i64().unwrap_or(0) != 0 {
            return Err(format!(
                "获取二维码失败: {}",
                data["desc"].as_str().unwrap_or("未知错误")
            ));
        }
        Ok(data)
    }

    pub fn complete_qr_login(&mut self, login_data: &Value, timeout: u64) -> Result<(), String> {
        let lp = login_data["lp"]
            .as_str()
            .ok_or_else(|| "登录数据缺少 lp".to_string())?;
        let ua = self.ua();
        let headers = vec![
            ("User-Agent".to_string(), ua),
            ("Accept-Encoding".to_string(), "gzip".to_string()),
            (
                "Content-Type".to_string(),
                "application/x-www-form-urlencoded".to_string(),
            ),
            ("Connection".to_string(), "keep-alive".to_string()),
        ];

        let resp = self.http("GET", lp, &headers, None, Duration::from_secs(timeout))?;
        let lp_data = parse_service(&resp.body)?;
        if lp_data["code"].as_i64().unwrap_or(0) != 0 {
            return Err(format!(
                "登录失败: {}",
                lp_data["desc"].as_str().unwrap_or("未知错误")
            ));
        }

        for key in [
            "psecurity",
            "nonce",
            "ssecurity",
            "passToken",
            "userId",
            "cUserId",
        ] {
            let value = lp_data
                .get(key)
                .cloned()
                .ok_or_else(|| format!("登录响应缺少 {key}"))?;
            self.auth.set(key, value);
        }

        let callback = lp_data["location"]
            .as_str()
            .ok_or_else(|| "登录响应缺少 location".to_string())?
            .to_string();
        // The callback needs the session cookies established while polling
        // `lp`; upstream keeps one requests.Session for both calls.
        let mut callback_headers = headers.clone();
        callback_headers.push(("Cookie".to_string(), self.cookie_service()));
        let callback_resp =
            self.http_get_follow(&callback, &callback_headers, Duration::from_secs(30))?;
        if callback_resp.status != 200 {
            return Err(format!("登录回调失败: HTTP {}", callback_resp.status));
        }

        let expire = chrono::Utc::now().timestamp_millis() + 30 * 24 * 3600 * 1000;
        self.auth.set("expireTime", json!(expire));
        self.auth.save()?;
        self.available_cache = Some((true, Instant::now()));
        self.invalidate_device_cache();
        Ok(())
    }

    pub fn login_begin(&mut self) -> Result<Value, String> {
        if self.available() {
            return Ok(json!({ "refreshed": true, "message": "凭证仍然有效" }));
        }
        let data = self.get_qr_login_data()?;
        if data["refreshed"].as_bool() == Some(true) {
            return Ok(json!({ "refreshed": true }));
        }
        self.pending_login = Some(data.clone());
        Ok(json!({
            "refreshed": false,
            "qr_url": data["qr"],
            "login_url": data["loginUrl"],
            "message": "请用米家 APP 扫描二维码"
        }))
    }

    pub fn login_poll(&mut self, timeout: u64) -> Result<Value, String> {
        let data = self
            .pending_login
            .clone()
            .ok_or_else(|| "没有进行中的登录，请先调用 login_begin".to_string())?;
        self.complete_qr_login(&data, timeout)?;
        self.pending_login = None;
        Ok(json!({ "ok": true }))
    }

    pub fn login(&mut self) -> Result<Value, String> {
        let started = self.login_begin()?;
        if started["refreshed"].as_bool() == Some(true) {
            return Ok(started);
        }
        self.login_poll(120)?;
        Ok(json!({ "ok": true }))
    }

    // ------------------------------------------------------------ api

    pub fn request(
        &mut self,
        uri: &str,
        data: Value,
        refresh_token: bool,
    ) -> Result<Value, String> {
        if refresh_token {
            self.refresh_if_needed()?;
        }

        let ssecurity = self
            .auth
            .str("ssecurity")
            .ok_or_else(|| "缺少 ssecurity，请先登录".to_string())?
            .to_string();
        let body_json = serde_json::to_string(&data).map_err(|e| e.to_string())?;
        let nonce = crypto::gen_nonce();
        let signed = crypto::signed_nonce(&ssecurity, &nonce)?;
        let params = vec![("data".to_string(), body_json)];
        let encoded = crypto::enc_params(uri, "POST", &signed, &nonce, params, &ssecurity)?;
        let body = crypto::form_encode(&encoded);

        let ua = self.ua();
        let cookie = self.cookie_api();
        let headers = vec![
            ("User-Agent".to_string(), ua),
            ("accept-encoding".to_string(), "identity".to_string()),
            (
                "Content-Type".to_string(),
                "application/x-www-form-urlencoded".to_string(),
            ),
            ("miot-accept-encoding".to_string(), "GZIP".to_string()),
            (
                "miot-encrypt-algorithm".to_string(),
                "ENCRYPT-RC4".to_string(),
            ),
            (
                "x-xiaomi-protocal-flag-cli".to_string(),
                "PROTOCAL-HTTP2".to_string(),
            ),
            ("Cookie".to_string(), cookie),
        ];

        let url = format!("{}{}", self.base_url, uri);
        let resp = self.http("POST", &url, &headers, Some(&body), Duration::from_secs(30))?;
        if resp.status != 200 {
            return Err(format!(
                "HTTP {}: {}",
                resp.status,
                truncate(&resp.body, 200)
            ));
        }

        let payload = self.parse_payload(&resp.body, &nonce)?;
        let code = payload["code"].as_i64().unwrap_or(0);
        if code != 0 {
            let message = payload["message"]
                .as_str()
                .or_else(|| payload["desc"].as_str())
                .unwrap_or("未知错误");
            return Err(format!("code: {code}, message: {message}"));
        }
        payload
            .get("result")
            .cloned()
            .ok_or_else(|| "响应缺少 result".to_string())
    }

    pub fn homes(&mut self) -> Result<Value, String> {
        if let Some((homes, at)) = &self.homes_cache {
            if at.elapsed() < self.device_cache_ttl {
                return Ok(homes.clone());
            }
        }
        let result = self.request(
            "/v2/homeroom/gethome_merged",
            json!({
                "fg": true,
                "fetch_share": true,
                "fetch_share_dev": true,
                "fetch_cariot": true,
                "limit": 300,
                "app_ver": 7,
                "plat_form": 0
            }),
            true,
        )?;
        let homes = result.get("homelist").cloned().unwrap_or_else(|| json!([]));
        self.homes_cache = Some((homes.clone(), Instant::now()));
        Ok(homes)
    }

    fn home_owner(&mut self, home_id: &str) -> Result<i64, String> {
        let homes = self.homes()?;
        for home in homes.as_array().cloned().unwrap_or_default() {
            if value_to_string(&home["id"]) == home_id {
                return home["uid"]
                    .as_i64()
                    .ok_or_else(|| format!("家庭 {home_id} 缺少 uid"));
            }
        }
        Err(format!("未找到 home_id={home_id} 的家庭"))
    }

    fn devices_in_home(&mut self, home_id: &str) -> Result<Vec<Value>, String> {
        let owner = self.home_owner(home_id)?;
        let home_id_num: i64 = home_id
            .parse()
            .map_err(|_| format!("非法 home_id: {home_id}"))?;

        let mut devices = Vec::new();
        let mut start_did = String::new();
        loop {
            let result = self.request(
                "/home/home_device_list",
                json!({
                    "home_owner": owner,
                    "home_id": home_id_num,
                    "limit": 200,
                    "start_did": start_did,
                    "get_split_device": true,
                    "support_smart_home": true,
                    "get_cariot_device": true,
                    "get_third_device": true
                }),
                true,
            )?;

            let infos = result["device_info"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            if infos.is_empty() {
                break;
            }
            for mut device in infos {
                if let Some(obj) = device.as_object_mut() {
                    obj.insert("home_id".to_string(), json!(home_id));
                }
                devices.push(device);
            }

            start_did = result["max_did"].as_str().unwrap_or("").to_string();
            let has_more = result["has_more"].as_bool().unwrap_or(false);
            if !has_more || start_did.is_empty() {
                break;
            }
        }
        Ok(devices)
    }

    pub fn devices(&mut self) -> Result<Vec<Value>, String> {
        let homes = self.homes()?;
        let mut devices = Vec::new();
        for home in homes.as_array().cloned().unwrap_or_default() {
            let home_id = value_to_string(&home["id"]);
            devices.extend(self.devices_in_home(&home_id)?);
        }
        Ok(devices)
    }

    pub fn shared_devices(&mut self) -> Result<Vec<Value>, String> {
        let result = self.request(
            "/v2/home/device_list_page",
            json!({
                "ssid": "<unknown ssid>",
                "bssid": "02:00:00:00:00:00",
                "getVirtualModel": true,
                "getHuamiDevices": 1,
                "get_split_device": true,
                "support_smart_home": true,
                "get_cariot_device": true,
                "get_third_device": true,
                "get_phone_device": true,
                "get_miwear_device": true
            }),
            true,
        )?;

        let list = result["list"].as_array().cloned().unwrap_or_default();
        Ok(list
            .into_iter()
            .filter(|device| device["owner"].as_bool().unwrap_or(false))
            .map(|mut device| {
                if let Some(obj) = device.as_object_mut() {
                    obj.insert("home_id".to_string(), json!("shared"));
                }
                device
            })
            .collect())
    }

    pub fn all_devices(&mut self) -> Result<Vec<Value>, String> {
        if let Some((devices, at)) = &self.devices_cache {
            if at.elapsed() < self.device_cache_ttl {
                return Ok(devices.clone());
            }
        }
        let mut devices = self.devices()?;
        devices.extend(self.shared_devices()?);
        self.devices_cache = Some((devices.clone(), Instant::now()));
        Ok(devices)
    }

    /// Drop cached home / device lists, e.g. after a new account signs in.
    fn invalidate_device_cache(&mut self) {
        self.homes_cache = None;
        self.devices_cache = None;
    }

    pub fn scenes(&mut self) -> Result<Value, String> {
        let homes = self.homes()?;
        let mut scenes = Vec::new();
        for home in homes.as_array().cloned().unwrap_or_default() {
            let home_id = value_to_string(&home["id"]);
            let owner = self.home_owner(&home_id)?;
            let result = self.request(
                "/appgateway/miot/appsceneservice/AppSceneService/GetSimpleSceneList",
                json!({
                    "app_version": 12,
                    "get_type": 2,
                    "home_id": home_id,
                    "owner_uid": owner
                }),
                true,
            )?;
            if let Some(list) = result
                .get("manual_scene_info_list")
                .and_then(|v| v.as_array())
            {
                for scene in list {
                    let mut scene = scene.clone();
                    if let Some(obj) = scene.as_object_mut() {
                        obj.insert("home_id".to_string(), json!(home_id));
                    }
                    scenes.push(scene);
                }
            }
        }
        Ok(Value::Array(scenes))
    }

    pub fn run_scene(&mut self, scene_key: &str) -> Result<Value, String> {
        if self.dry_run {
            return Ok(json!({
                "code": 0,
                "dry_run": true,
                "scene": scene_key
            }));
        }
        let scenes = self.scenes()?;
        let list = scenes.as_array().cloned().unwrap_or_default();

        let target = list
            .iter()
            .find(|scene| scene["scene_id"].as_str() == Some(scene_key))
            .cloned()
            .or_else(|| {
                let matches: Vec<_> = list
                    .iter()
                    .filter(|scene| scene["name"].as_str() == Some(scene_key))
                    .cloned()
                    .collect();
                if matches.len() == 1 {
                    Some(matches[0].clone())
                } else {
                    None
                }
            })
            .ok_or_else(|| format!("未找到场景: {scene_key}"))?;

        let scene_id = target["scene_id"]
            .as_str()
            .ok_or_else(|| "场景缺少 scene_id".to_string())?
            .to_string();
        let home_id = target["home_id"]
            .as_str()
            .ok_or_else(|| "场景缺少 home_id".to_string())?
            .to_string();
        let owner = self.home_owner(&home_id)?;

        self.request(
            "/appgateway/miot/appsceneservice/AppSceneService/NewRunScene",
            json!({
                "scene_id": scene_id,
                "scene_type": 2,
                "phone_id": "null",
                "home_id": home_id,
                "owner_uid": owner
            }),
            true,
        )
    }

    /// 耗材列表。`home_id` 为 None 时遍历所有家庭，对应上游
    /// `get_consumable_items` / `_get_consumable_items`。
    pub fn consumables(&mut self, home_id: Option<&str>) -> Result<Value, String> {
        let homes = match home_id {
            Some(id) => vec![json!({ "id": id })],
            None => self.homes()?.as_array().cloned().unwrap_or_default(),
        };

        let mut items = Vec::new();
        for home in homes {
            let id = value_to_string(&home["id"]);
            if id.is_empty() {
                continue;
            }
            items.extend(self.consumables_in_home(&id)?);
        }
        Ok(Value::Array(items))
    }

    fn consumables_in_home(&mut self, home_id: &str) -> Result<Vec<Value>, String> {
        let owner = self.home_owner(home_id)?;
        let home_id_num: i64 = home_id
            .parse()
            .map_err(|_| format!("非法 home_id: {home_id}"))?;

        let result = self.request(
            "/v2/home/standard_consumable_items",
            json!({
                "home_id": home_id_num,
                "owner_id": owner,
                "filter_ignore": true
            }),
            true,
        )?;

        let mut items = Vec::new();
        let raw = result["items"]
            .as_array()
            .and_then(|list| list.first())
            .and_then(|first| first["consumes_data"].as_array());

        for item in raw.cloned().unwrap_or_default() {
            let mut item = item;
            // 上游把只含一项的 details 数组展开成对象。
            let unwrap = item
                .get("details")
                .and_then(|d| d.as_array())
                .map(|d| d.len() == 1)
                .unwrap_or(false);
            if unwrap {
                item["details"] = item["details"][0].clone();
            }
            if let Some(obj) = item.as_object_mut() {
                obj.insert("home_id".to_string(), json!(home_id));
            }
            items.push(item);
        }
        Ok(items)
    }

    /// 设备统计。参数原样透传给 `/v2/user/statistics`，对应上游
    /// `get_statistics`：传对象返回单个结果，传数组返回结果数组。
    ///
    /// `key` 在不同型号上写法不同（`5.1` 或 `prop.5.1`），这里在
    /// `code: -8 invalid params` 时自动换一种写法重试一次。
    pub fn statistics(&mut self, query: Value) -> Result<Value, String> {
        let single = query.is_object();
        let queries = match query {
            Value::Array(items) => items,
            other => vec![other],
        };

        let mut results = Vec::new();
        for param in queries {
            results.push(self.statistics_one(param)?);
        }

        if single {
            Ok(results.into_iter().next().unwrap_or(Value::Null))
        } else {
            Ok(Value::Array(results))
        }
    }

    fn statistics_one(&mut self, mut param: Value) -> Result<Value, String> {
        let key = param
            .get("key")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        match self.request("/v2/user/statistics", param.clone(), true) {
            Ok(value) => Ok(value),
            Err(err) if err.starts_with("code: -8") => match alternate_key(&key) {
                Some(alt) => {
                    if let Some(obj) = param.as_object_mut() {
                        obj.insert("key".to_string(), json!(alt));
                    }
                    self.request("/v2/user/statistics", param, true)
                }
                None => Err(err),
            },
            Err(err) => Err(err),
        }
    }

    /// 设备属性历史记录，对应云端 `user/get_user_device_data`。
    ///
    /// 与 [`Client::statistics`] 的按小时/按天聚合不同，这里返回原始上报点，
    /// 适合温度、湿度、亮度、功率等任意数值属性。参数原样透传，需要
    /// `did` / `key`（`siid.piid`）/ `type`（通常 `prop`）/
    /// `time_start` / `time_end` / `limit`。
    pub fn device_data(&mut self, query: Value) -> Result<Value, String> {
        self.request("/user/get_user_device_data", query, true)
    }

    pub fn get_props(&mut self, params: Value) -> Result<Value, String> {
        self.request(
            "/miotspec/prop/get",
            json!({ "params": params, "datasource": 1 }),
            true,
        )
    }

    pub fn set_props(&mut self, params: Value) -> Result<Value, String> {
        if self.dry_run {
            let items = params.as_array().cloned().unwrap_or_default();
            return Ok(Value::Array(
                items
                    .into_iter()
                    .map(|item| {
                        json!({
                            "did": item.get("did").cloned().unwrap_or(Value::Null),
                            "siid": item.get("siid").cloned().unwrap_or(Value::Null),
                            "piid": item.get("piid").cloned().unwrap_or(Value::Null),
                            "code": 1
                        })
                    })
                    .collect(),
            ));
        }
        self.request("/miotspec/prop/set", json!({ "params": params }), true)
    }

    pub fn action(&mut self, params: Value) -> Result<Value, String> {
        if self.dry_run {
            return Ok(json!({ "code": 1 }));
        }
        self.request("/miotspec/action", json!({ "params": params }), true)
    }

    pub fn get_spec(&mut self, spec_type: &str) -> Result<Value, String> {
        if spec_type.trim().is_empty() {
            return Err("spec_type 为空".to_string());
        }
        if let Some(cached) = self.spec_cache.get(spec_type) {
            return Ok(cached.clone());
        }

        let disk_cache = self.read_spec_cache(spec_type);
        if let Some((spec, true)) = &disk_cache {
            let spec = spec.clone();
            self.spec_cache.insert(spec_type.to_string(), spec.clone());
            return Ok(spec);
        }

        match self.fetch_spec(spec_type) {
            Ok(parsed) => {
                self.write_spec_cache(spec_type, &parsed);
                self.spec_cache
                    .insert(spec_type.to_string(), parsed.clone());
                Ok(parsed)
            }
            Err(error) => {
                // A stale spec is still more useful than a missing detail page.
                if let Some((spec, _)) = disk_cache {
                    self.spec_cache.insert(spec_type.to_string(), spec.clone());
                    return Ok(spec);
                }
                Err(error)
            }
        }
    }

    fn fetch_spec(&mut self, spec_type: &str) -> Result<Value, String> {
        let encoded = crypto::quote_plus(spec_type);
        let headers = vec![(
            "User-Agent".to_string(),
            format!("mijiaAPI/{}", crate::VERSION),
        )];
        let mut last_error = "获取设备规格失败".to_string();

        for host in ["https://miot-spec.org", "https://spec.miot-spec.com"] {
            let url = format!("{host}/miot-spec-v2/instance?type={encoded}");
            match self.http("GET", &url, &headers, None, Duration::from_secs(30)) {
                Ok(resp) if resp.status == 200 => match serde_json::from_str::<Value>(&resp.body) {
                    Ok(content) if content.get("services").is_some() => {
                        return Ok(spec::parse(spec_type, &content));
                    }
                    Ok(_) => last_error = format!("{host} 返回的规格缺少 services"),
                    Err(error) => last_error = format!("{host} 规格 JSON 解析失败: {error}"),
                },
                Ok(resp) => {
                    last_error = format!("{host} 获取设备规格失败: HTTP {}", resp.status);
                }
                Err(error) => last_error = format!("{host} 获取设备规格失败: {error}"),
            }
        }
        Err(last_error)
    }

    fn spec_cache_path(&self, spec_type: &str) -> Option<PathBuf> {
        let dir = self.spec_cache_dir.as_ref()?;
        Some(dir.join(spec_cache_name(spec_type)))
    }

    fn read_spec_cache(&self, spec_type: &str) -> Option<(Value, bool)> {
        let path = self.spec_cache_path(spec_type)?;
        let text = std::fs::read_to_string(path).ok()?;
        let payload: Value = serde_json::from_str(&text).ok()?;
        if payload["spec_type"].as_str() != Some(spec_type) {
            return None;
        }
        let spec = payload.get("spec")?.clone();
        spec.get("services")?;
        let fetched_at = payload["fetched_at"].as_u64().unwrap_or(0);
        let now = chrono::Utc::now().timestamp().max(0) as u64;
        let fresh = now.saturating_sub(fetched_at) < SPEC_CACHE_TTL.as_secs();
        Some((spec, fresh))
    }

    fn write_spec_cache(&self, spec_type: &str, spec: &Value) {
        let Some(path) = self.spec_cache_path(spec_type) else {
            return;
        };
        if let Some(parent) = path.parent() {
            if std::fs::create_dir_all(parent).is_err() {
                return;
            }
        }
        let payload = json!({
            "spec_type": spec_type,
            "fetched_at": chrono::Utc::now().timestamp(),
            "spec": spec,
        });
        if let Ok(text) = serde_json::to_string(&payload) {
            let _ = std::fs::write(path, text);
        }
    }
}

fn spec_cache_name(spec_type: &str) -> String {
    let mut name = String::with_capacity(spec_type.len());
    for ch in spec_type.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.') {
            name.push(ch);
        } else {
            name.push('_');
        }
    }
    format!("{name}.json")
}

fn detect_locale() -> String {
    for key in ["LC_ALL", "LC_CTYPE", "LANG"] {
        if let Ok(value) = std::env::var(key) {
            if value.is_empty() || value == "C" || value == "POSIX" {
                continue;
            }
            let base = value
                .split('.')
                .next()
                .unwrap_or("")
                .split('@')
                .next()
                .unwrap_or("")
                .replace('-', "_");
            if base.contains('_') {
                return base;
            }
        }
    }
    "zh_CN".to_string()
}

fn timezone_string() -> String {
    let offset = chrono::Local::now().offset().local_minus_utc();
    let sign = if offset < 0 { '-' } else { '+' };
    let abs = offset.abs();
    format!("GMT{}{:02}:{:02}", sign, abs / 3600, (abs % 3600) / 60)
}

#[cfg(unix)]
fn dst_info() -> (i32, i64) {
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut tm);
        let is_daylight = if tm.tm_isdst > 0 { 1 } else { 0 };
        (is_daylight, tm.tm_isdst as i64 * 3600 * 1000)
    }
}

/// Windows has no `localtime_r`; the cookie is informational only, so report
/// "no DST". `timezone` still comes from the system via chrono.
#[cfg(not(unix))]
fn dst_info() -> (i32, i64) {
    (0, 0)
}

fn origin(url: &str) -> String {
    if let Some(pos) = url.find("://") {
        let rest = &url[pos + 3..];
        let host = rest.split('/').next().unwrap_or("");
        return format!("{}://{}", &url[..pos], host);
    }
    String::new()
}

fn parse_service(body: &str) -> Result<Value, String> {
    let text = body.trim().trim_start_matches("&&&START&&&");
    serde_json::from_str(text)
        .map_err(|e| format!("登录响应解析失败: {e}: {}", truncate(body, 200)))
}

fn parse_query(url: &str) -> Value {
    let query = url.split_once('?').map(|(_, q)| q).unwrap_or("");
    let mut map = Map::new();
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        map.insert(
            crypto::percent_decode(k),
            Value::String(crypto::percent_decode(v)),
        );
    }
    Value::Object(map)
}

pub fn value_to_string(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    text.chars().take(max).collect::<String>() + "..."
}

/// Fold one availability probe into the cached verdict.
///
/// An explicit auth rejection overrides the cache with `false`; a successful
/// probe overrides it with `true`. Any other failure is a transient probe
/// error and keeps the last known verdict (optimistically `true` before the
/// first probe), so a network hiccup cannot flip a healthy user to "not
/// logged in". Keeping this pure makes the behaviour testable without network.
fn resolve_probe(cached: Option<(bool, Instant)>, probe: Result<(), String>) -> bool {
    match probe {
        Ok(()) => true,
        Err(error) if auth_rejected(&error) => false,
        Err(_) => cached.map(|(v, _)| v).unwrap_or(true),
    }
}

/// Distinguish a rejected credential from a failed availability probe.
///
/// `request()` flattens every failure into a string, so this is a deliberately
/// narrow whitelist: only an explicit authentication rejection marks the
/// credential invalid. Anything else (timeouts, DNS, connection resets, 5xx)
/// is treated as a transient probe failure so a healthy user is not sent to
/// the login screen. When `request()` becomes typed-error based this helper
/// can be replaced by a simple variant match.
fn auth_rejected(error: &str) -> bool {
    error.starts_with("HTTP 401")
        || error.starts_with("HTTP 403")
        || error.contains("请先登录")
        || error.contains("登录已过期")
        || error.contains("登录失效")
        || error.contains("凭证失效")
        || error.contains("凭证已过期")
}

/// Boolean env flags accept `1`, `true`, `yes` and `on` in any case.
fn env_flag(name: &str) -> bool {
    std::env::var(name)
        .map(|value| parse_flag(&value))
        .unwrap_or(false)
}

fn parse_flag(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

/// 统计 key 的另一种写法：`5.1` <-> `prop.5.1`。
///
/// 小米统计接口的 `key` 是「统计上报的字段名」，不同型号配置不同：
/// 多数设备用 `siid.piid`，部分设备（如 `chuangmi.plug.212a01`）要求
/// `prop.siid.piid`。这里只对形如数字.数字的 key 做互换。
fn alternate_key(key: &str) -> Option<String> {
    if let Some(rest) = key.strip_prefix("prop.") {
        return is_siid_piid(rest).then(|| rest.to_string());
    }
    is_siid_piid(key).then(|| format!("prop.{key}"))
}

fn is_siid_piid(key: &str) -> bool {
    match key.split_once('.') {
        Some((siid, piid)) => {
            !siid.is_empty()
                && !piid.is_empty()
                && siid.chars().all(|c| c.is_ascii_digit())
                && piid.chars().all(|c| c.is_ascii_digit())
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statistics_key_alternates() {
        assert_eq!(alternate_key("5.1").as_deref(), Some("prop.5.1"));
        assert_eq!(alternate_key("prop.5.1").as_deref(), Some("5.1"));
        assert_eq!(alternate_key("powerCost"), None);
        assert_eq!(alternate_key("prop.powerCost"), None);
        assert_eq!(alternate_key("5"), None);
        assert_eq!(alternate_key("prop."), None);
    }

    #[test]
    fn availability_probe_tolerates_transient_failures() {
        let now = Instant::now();

        // First probe succeeds -> available.
        let cached = Some((true, now));
        assert!(resolve_probe(cached, Ok(())));

        // A network hiccup keeps the last known healthy verdict. This is the
        // exact jitter that used to flip the UI to the login screen.
        assert!(resolve_probe(
            cached,
            Err("HTTP 请求失败: connection timed out".to_string())
        ));
        assert!(resolve_probe(
            cached,
            Err("HTTP 500: upstream error".to_string())
        ));
        assert!(resolve_probe(
            cached,
            Err("读取响应失败: connection reset".to_string())
        ));

        // Before any successful probe, a transient failure is optimistic.
        assert!(resolve_probe(
            None,
            Err("HTTP 请求失败: dns failure".to_string())
        ));

        // An explicit rejection does override to unavailable.
        assert!(!resolve_probe(
            cached,
            Err("code: -1, message: 登录已过期，请重新登录".to_string())
        ));
        assert!(!resolve_probe(
            cached,
            Err("HTTP 401: Unauthorized".to_string())
        ));
        assert!(!resolve_probe(
            cached,
            Err("缺少 ssecurity，请先登录".to_string())
        ));

        // Once genuinely unavailable, a transient failure keeps that verdict
        // (until the short UNAVAILABLE_TTL allows a fresh probe).
        assert!(!resolve_probe(
            Some((false, now)),
            Err("HTTP 请求失败: connection timed out".to_string())
        ));

        // A later success recovers the credential.
        assert!(resolve_probe(Some((false, now)), Ok(())));
    }

    #[test]
    fn auth_rejected_only_matches_explicit_failures() {
        for error in [
            "HTTP 401 Unauthorized",
            "HTTP 403 Forbidden",
            "code: -1, message: 请先登录",
            "登录已过期，请重新登录",
            "凭证失效，请重新登录",
        ] {
            assert!(auth_rejected(error), "{error} should count as rejected");
        }
        for error in [
            "HTTP 请求失败: connection timed out",
            "HTTP 500: upstream error",
            "读取响应失败: connection reset",
            "登录响应解析失败: key error",
        ] {
            assert!(!auth_rejected(error), "{error} should count as transient");
        }
    }

    #[test]
    fn dry_run_flag_parsing() {
        for value in ["1", "true", "TRUE", " yes ", "on"] {
            assert!(parse_flag(value), "{value} should enable dry run");
        }
        for value in ["0", "false", "no", "off", ""] {
            assert!(!parse_flag(value), "{value} should not enable dry run");
        }
    }

    #[test]
    fn dry_run_short_circuits_writes() {
        let dir = std::env::temp_dir().join(format!(
            "mijia-dry-run-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let mut client = Client::new(dir.join("auth.json").to_str().expect("utf-8 temp path"));
        client.dry_run = true;

        let written = client
            .set_props(json!([{ "did": "1", "siid": 2, "piid": 3, "value": true }]))
            .expect("synthetic write");
        assert_eq!(written[0]["code"], 1);
        assert_eq!(written[0]["siid"], 2);

        assert_eq!(
            client.action(json!({})).expect("synthetic action")["code"],
            1
        );
        let scene = client.run_scene("test-scene").expect("synthetic scene");
        assert_eq!(scene["dry_run"], true);
        assert_eq!(scene["scene"], "test-scene");
    }

    #[test]
    fn qr_login_callback_carries_session_cookie() {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind test server");
        listener
            .set_nonblocking(true)
            .expect("nonblocking listener");
        let addr = listener.local_addr().expect("local addr");
        let server = std::thread::spawn(move || {
            let mut requests = Vec::new();
            let deadline = Instant::now() + Duration::from_secs(5);
            for _ in 0..2 {
                let mut stream = loop {
                    match listener.accept() {
                        Ok((stream, _)) => break stream,
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            assert!(
                                Instant::now() < deadline,
                                "timed out waiting for the login request"
                            );
                            std::thread::sleep(Duration::from_millis(10));
                        }
                        Err(error) => panic!("accept failed: {error}"),
                    }
                };
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .expect("read timeout");
                let mut buf = [0u8; 8192];
                let n = stream.read(&mut buf).expect("read request");
                let request = String::from_utf8_lossy(&buf[..n]).to_string();
                let first = request.lines().next().unwrap_or("").to_string();
                requests.push(request);

                let is_poll = first.contains("/lp");
                let body = if is_poll {
                    format!(
                        r#"{{"code":0,"psecurity":"p","nonce":"n","ssecurity":"s","passToken":"pt","userId":"42","cUserId":"cu","location":"http://{addr}/callback"}}"#
                    )
                } else {
                    "ok".to_string()
                };
                let mut response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n",
                    body.len()
                );
                if is_poll {
                    response.push_str("Set-Cookie: serviceToken=tok; Path=/\r\n");
                }
                response.push_str("\r\n");
                response.push_str(&body);
                stream
                    .write_all(response.as_bytes())
                    .expect("write response");
            }
            requests
        });

        let dir = std::env::temp_dir().join(format!(
            "mijia-qr-login-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let auth = dir.join("auth.json");
        let mut client = Client::new(auth.to_str().expect("utf-8 temp path"));
        client.auth.set_str("deviceId", "dev");
        client.auth.set_str("pass_o", "po");
        client.auth.set_str("passToken", "old");
        client.auth.set_str("userId", "1");
        client.auth.set_str("cUserId", "old");

        let login = json!({ "lp": format!("http://{addr}/lp") });
        client
            .complete_qr_login(&login, 5)
            .expect("complete synthetic login");

        let requests = server.join().expect("test server");
        assert!(requests[1].contains("Cookie:"));
        assert!(requests[1].contains("passToken=pt"));
        assert!(requests[1].contains("userId=42"));
        assert_eq!(client.auth.str("serviceToken"), Some("tok"));
        assert_eq!(client.auth.str("userId"), Some("42"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn spec_cache_roundtrips() {
        let dir = std::env::temp_dir().join(format!(
            "mijia-spec-cache-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let auth = dir.join("auth.json");
        let client = Client::new(auth.to_str().expect("utf-8 temp path"));
        let spec = json!({ "services": [{ "iid": 2, "properties": [] }] });

        client.write_spec_cache("urn:miot-spec-v2:device:test:1", &spec);
        let (cached, fresh) = client
            .read_spec_cache("urn:miot-spec-v2:device:test:1")
            .expect("cached spec");
        assert!(fresh);
        assert_eq!(cached, spec);

        // Missing or mismatched files must not be treated as cache hits.
        assert!(client.read_spec_cache("urn:other").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
