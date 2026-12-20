//! Public full-catalog downloads take no project data or caller-supplied URL.
use chrono::{Days, Utc};
use philon_radar_advisory::{parse_epss_csv_gz, HttpRequest, HttpTransport, UreqHttpTransport};
use philon_radar_core::EPSS_CSV_DESTINATION;
use serde_json::Value;

const CISA: &str = "https://raw.githubusercontent.com";
const KEV:&str="https://raw.githubusercontent.com/cisagov/kev-data/develop/known_exploited_vulnerabilities.json";

pub fn download(source: &str, origin: &str) -> Result<Value, String> {
    fetch(&UreqHttpTransport::default(), source, origin)
}

fn fetch(http: &dyn HttpTransport, source: &str, origin: &str) -> Result<Value, String> {
    let today = Utc::now().date_naive();
    let urls = match (source, origin) {
        ("kev", CISA) => vec![KEV.to_string()],
        ("epss", EPSS_CSV_DESTINATION) => [today, today - Days::new(1)]
            .map(|date| format!("{EPSS_CSV_DESTINATION}/epss_scores-{date}.csv.gz"))
            .to_vec(),
        _ => return Err("Review and approve the catalog source again.".into()),
    };
    for url in urls {
        let response = http.send(&HttpRequest::get(url)).map_err(|_| {
            "Cannot download the catalog. Check connectivity or import a local file."
        })?;
        if source == "epss" && matches!(response.status, 403 | 404) {
            continue;
        }
        if response.status != 200 {
            return Err(format!("Catalog unavailable (HTTP {}).", response.status));
        }
        if source == "kev" {
            let raw = std::str::from_utf8(&response.body).map_err(|_| "Invalid KEV encoding.")?;
            let catalog = crate::portfolio::kev(raw)?;
            if catalog["ids"].as_array().is_none_or(Vec::is_empty) {
                return Err("Empty KEV catalog.".into());
            }
            return Ok(catalog);
        }
        let catalog = parse_epss_csv_gz(&response.body, 32 * 1024 * 1024, false)
            .map_err(|_| "Invalid or oversized EPSS file.")?;
        if catalog.entries.is_empty() {
            return Err("Empty EPSS catalog.".into());
        }
        return crate::portfolio::forecast(catalog);
    }
    Err("Daily EPSS file unavailable. Try again later or import local JSON.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use philon_radar_advisory::{HttpResponse, TransportError};
    use std::sync::Mutex;
    #[derive(Default)]
    struct Replay(Mutex<Vec<String>>);
    impl HttpTransport for Replay {
        fn send(&self, r: &HttpRequest) -> Result<HttpResponse, TransportError> {
            assert_eq!(r.method, "GET");
            assert!(r.body.is_none() && !r.url.contains('?'));
            self.0.lock().unwrap().push(r.url.clone());
            Ok(HttpResponse{status:if r.url==KEV {200}else{404},body:br#"{"dateReleased":"2020-01-01T00:00:00Z","vulnerabilities":[{"cveID":"CVE-2025-1001"}]}"#.to_vec(),retry_after_secs:None})
        }
    }
    #[test]
    fn exact_approval_only_and_bounded_fallback() {
        let http = Replay::default();
        assert!(fetch(&http, "kev", EPSS_CSV_DESTINATION).is_err());
        assert!(http.0.lock().unwrap().is_empty());
        assert_eq!(fetch(&http, "kev", CISA).unwrap()["stale"], true);
        assert!(fetch(&http, "epss", EPSS_CSV_DESTINATION).is_err());
        let urls = http.0.lock().unwrap();
        assert_eq!(urls.len(), 3);
        assert_eq!(urls[0], KEV);
        assert!(urls[1].starts_with("https://epss.empiricalsecurity.com/epss_scores-"));
        assert_ne!(urls[1], urls[2]);
    }
    #[test]
    #[ignore = "opt-in public catalog check, no project data"]
    fn public_catalogs() {
        for (source, origin, field) in [
            ("kev", CISA, "ids"),
            ("epss", EPSS_CSV_DESTINATION, "scores"),
        ] {
            let value = download(source, origin).unwrap();
            let n = value[field]
                .as_array()
                .map(Vec::len)
                .or_else(|| value[field].as_object().map(|m| m.len()))
                .unwrap();
            println!("{source} {} {n}", value["date"]);
            assert!(n > 0);
        }
    }
}
