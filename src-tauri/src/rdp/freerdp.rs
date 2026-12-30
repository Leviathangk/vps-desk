use super::launcher::sanitize_rdp_username;
use crate::models::{RdpLaunchOutcome, RdpPreferences, RdpResizeMode, WorkAccountInfo};
use std::path::Path;
use std::process::Stdio;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use tokio::time::{timeout, Duration};

#[cfg(target_arch = "aarch64")]
const CLIENT: &str = "/opt/homebrew/opt/freerdp/bin/sdl-freerdp";
#[cfg(not(target_arch = "aarch64"))]
const CLIENT: &str = "/usr/local/opt/freerdp/bin/sdl-freerdp";

fn connection_options(
    port: u16,
    creds: &WorkAccountInfo,
    prefs: &RdpPreferences,
    cert_output: &str,
) -> Result<String, String> {
    prefs.validate()?;
    let username = sanitize_rdp_username(&creds.username)?;
    // /args-from:stdin reads one argument per line. Never allow an extra option.
    if creds.password.is_empty() || creds.password.contains(['\r', '\n', '\0']) {
        return Err("工作密码为空或包含非法字符，无法自动登录。".into());
    }
    let fingerprint = cert_output.trim().split_once('=').map_or("", |(_, fp)| fp);
    if fingerprint.len() != 95
        || !fingerprint
            .split(':')
            .all(|pair| pair.len() == 2 && pair.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return Err("xrdp 证书指纹格式错误，已停止自动登录。".into());
    }

    // The SDL progress dialog can cancel a slow macOS connection before xrdp login.
    let mut options = format!(
        "/v:127.0.0.1:{port}\n/u:{username}\n/sec:tls\n/cert:deny,fingerprint:sha256:{fingerprint}\n\
         /size:{}x{}\n+clipboard\n-sdl-connection-dialog\n/log-level:OFF\n",
        prefs.width, prefs.height
    );
    if prefs.fullscreen {
        options.push_str("/f\n");
    }
    match prefs.resize_mode {
        RdpResizeMode::Original => {}
        RdpResizeMode::Scale => options.push_str("+smart-sizing\n"),
        RdpResizeMode::Dynamic => options.push_str("+dynamic-resolution\n"),
    }
    Ok(options)
}

pub async fn launch(
    port: u16,
    creds: &WorkAccountInfo,
    prefs: &RdpPreferences,
    cert_output: &str,
) -> Result<RdpLaunchOutcome, String> {
    let options = connection_options(port, creds, prefs, cert_output)?;
    // Use Homebrew's fixed path, never search PATH for a credential recipient.
    if !Path::new(CLIENT).is_file() {
        return Err(
            "未找到 FreeRDP，请运行 brew install freerdp 或在桌面设置中改用 Windows App。".into(),
        );
    }
    let mut child = Command::new(CLIENT)
        .arg("/args-from:stdin")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("无法启动 FreeRDP：{e}"))?;

    let send = async {
        let mut pipe = child.stdin.take().expect("piped stdin");
        pipe.write_all(options.as_bytes()).await?;
        pipe.write_all(b"/p:").await?;
        pipe.write_all(creds.password.as_bytes()).await?;
        pipe.write_all(b"\n").await
    };
    if send.await.is_err() {
        let _ = child.kill().await;
        return Err("无法向 FreeRDP 传递工作账户凭据。".into());
    }
    // Catch immediate startup failures without waiting for the desktop to close.
    if timeout(Duration::from_secs(1), child.wait()).await.is_ok() {
        return Err(
            "FreeRDP 启动后已退出，请检查客户端版本和 xrdp 证书或改用 Windows App。".into(),
        );
    }
    tokio::spawn(async move {
        let _ = child.wait().await;
    });
    Ok(RdpLaunchOutcome::Launched {
        local_address: format!("127.0.0.1:{port}"),
        username: creds.username.clone(),
        password_injected: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account() -> WorkAccountInfo {
        WorkAccountInfo {
            username: "work".into(),
            password: "fixture with spaces".into(),
            hostname: String::new(),
        }
    }

    fn cert() -> String {
        format!("sha256 Fingerprint={}\n", ["A1"; 32].join(":"))
    }

    #[test]
    fn only_connects_to_the_tls_tunnel_and_preserves_display_options() {
        for (resize_mode, flag) in [
            (RdpResizeMode::Original, None),
            (RdpResizeMode::Dynamic, Some("+dynamic-resolution")),
            (RdpResizeMode::Scale, Some("+smart-sizing")),
        ] {
            let prefs = RdpPreferences {
                resize_mode,
                fullscreen: true,
                ..Default::default()
            };
            let opts = connection_options(24567, &account(), &prefs, &cert()).unwrap();
            let lines: Vec<_> = opts.lines().collect();
            assert_eq!(lines[0], "/v:127.0.0.1:24567");
            assert_eq!(lines[1], "/u:work");
            assert_eq!(lines[2], "/sec:tls");
            assert_eq!(
                lines[3],
                format!("/cert:deny,fingerprint:sha256:{}", ["A1"; 32].join(":"))
            );
            assert!(lines.contains(&"/size:1280x800"));
            assert!(lines.contains(&"/f"));
            assert!(lines.contains(&"+clipboard"));
            assert!(lines.contains(&"-sdl-connection-dialog"));
            assert!(!opts.contains(&account().password));
            assert_eq!(
                lines.contains(&"+dynamic-resolution"),
                flag == Some("+dynamic-resolution")
            );
            assert_eq!(
                lines.contains(&"+smart-sizing"),
                flag == Some("+smart-sizing")
            );
        }
    }

    #[test]
    fn rejects_missing_fingerprints_and_extra_stdin_options() {
        let prefs = RdpPreferences::default();
        for bad in [
            "",
            "sha256 Fingerprint=AA:BB",
            &cert().replace("A1", "zz"),
            &format!("{}/cert:ignore", cert()),
        ] {
            assert!(connection_options(1, &account(), &prefs, bad).is_err());
        }
        for bad in ["", "a\n/v:other", "b\r", "c\0"] {
            let mut creds = account();
            creds.password = bad.into();
            assert!(connection_options(1, &creds, &prefs, &cert()).is_err());
        }
    }
}
