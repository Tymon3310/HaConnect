pub fn copy_to_clipboard(text: &str) {
    for command in ["wl-copy", "xclip", "xsel"] {
        let mut child = match command {
            "wl-copy" => std::process::Command::new(command)
                .stdin(std::process::Stdio::piped())
                .spawn(),
            "xclip" => std::process::Command::new(command)
                .args(["-selection", "clipboard"])
                .stdin(std::process::Stdio::piped())
                .spawn(),
            "xsel" => std::process::Command::new(command)
                .args(["--clipboard", "--input"])
                .stdin(std::process::Stdio::piped())
                .spawn(),
            _ => unreachable!(),
        };

        if let Ok(ref mut child) = child {
            if let Some(stdin) = child.stdin.as_mut() {
                let _ = std::io::Write::write_all(stdin, text.as_bytes());
            }
            if child.wait().map(|status| status.success()).unwrap_or(false) {
                return;
            }
        }
    }
}
