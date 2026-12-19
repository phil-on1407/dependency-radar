// Only accept identifiers. Never pass a repository-provided URL to the system opener.
pub(super) fn detail_url(id: &str) -> Result<String, String> {
    let invalid = "Invalid public advisory identifier.";
    if id.len() > 128
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        || id.contains("..")
        || !id.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
    {
        return Err(invalid.into());
    }
    if let Some(cve) = id.strip_prefix("CVE-") {
        let (year, serial) = cve.split_once('-').ok_or(invalid)?;
        if year.len() != 4
            || serial.len() < 4
            || !year
                .bytes()
                .chain(serial.bytes())
                .all(|b| b.is_ascii_digit())
        {
            return Err(invalid.into());
        }
        Ok(format!("https://nvd.nist.gov/vuln/detail/{id}"))
    } else {
        Ok(format!("https://osv.dev/vulnerability/{id}"))
    }
}

#[tauri::command]
pub async fn open_advisory_detail(id: String) -> Result<(), String> {
    let url = detail_url(&id)?;
    #[cfg(target_os = "macos")]
    let opener = "/usr/bin/open";
    #[cfg(target_os = "windows")]
    let opener = "explorer.exe";
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let opener = "xdg-open";
    let status = tauri::async_runtime::spawn_blocking(move || {
        std::process::Command::new(opener).arg(url).status()
    })
    .await
    .map_err(|_| "Browser launch interrupted.")?
    .map_err(|_| "Could not open the advisory in your browser.")?;
    if !status.success() {
        return Err("The default browser did not open the advisory.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_constructs_fixed_public_detail_destinations() {
        assert_eq!(
            detail_url("CVE-2021-44906").unwrap(),
            "https://nvd.nist.gov/vuln/detail/CVE-2021-44906"
        );
        assert_eq!(
            detail_url("GHSA-xvch-5gv4-984h").unwrap(),
            "https://osv.dev/vulnerability/GHSA-xvch-5gv4-984h"
        );
        for bad in [
            "",
            "CVE-2020-123",
            "../outside",
            "--help",
            "https://evil.invalid",
            "CVE-2020-0001?x",
            "CVE-2020-0001\n",
        ] {
            assert!(detail_url(bad).is_err());
        }
    }
}
