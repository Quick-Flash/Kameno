/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Signs Kameno update files (format in `app-image`). Host only:
//!
//!     update-sign keygen          # once: private key + ../shared/app-image/src/update_key.rs
//!     update-sign sign IN OUT     # IN = kameno_app.bin, OUT = signed update file
//!
//! The private key stays outside the repository, in
//! `$KAMENO_UPDATE_KEY` or `~/.config/kameno/p4-update.key` (mode 600).

use std::path::PathBuf;
use std::process::ExitCode;

use ed25519_dalek::{Signer, SigningKey};

fn key_path() -> PathBuf {
    if let Some(path) = std::env::var_os("KAMENO_UPDATE_KEY") {
        return path.into();
    }
    let home = std::env::var_os("HOME").unwrap_or_default();
    PathBuf::from(home).join(".config/kameno/p4-update.key")
}

/// The key file holds the 32-byte Ed25519 secret seed.
fn load_key() -> Result<SigningKey, String> {
    let path = key_path();
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e} (run `update-sign keygen`)", path.display()))?;
    let seed: [u8; 32] = bytes.get(..32).and_then(|b| b.try_into().ok()).ok_or(format!("{}: not a key", path.display()))?;
    Ok(SigningKey::from_bytes(&seed))
}

fn key_source(pk: &[u8; 32]) -> String {
    let bytes: Vec<String> = pk.iter().map(|b| format!("0x{b:02x}")).collect();
    let rows: Vec<String> = bytes.chunks(8).map(|row| format!("    {},", row.join(", "))).collect();
    format!(
        "/* This Source Code Form is subject to the terms of the Mozilla Public\n \
         * License, v. 2.0. If a copy of the MPL was not distributed with this\n \
         * file, You can obtain one at https://mozilla.org/MPL/2.0/. */\n\n\
         //! The Ed25519 public key update files must be signed with. Written by\n\
         //! `update-sign keygen`; the private key is kept outside the repository.\n\n\
         pub const UPDATE_KEY: [u8; 32] = [\n{}\n];\n",
        rows.join("\n")
    )
}

fn keygen() -> Result<(), String> {
    let path = key_path();
    let pair = if path.exists() {
        println!("keeping existing key {}", path.display());
        load_key()?
    } else {
        let mut seed = [0u8; 32];
        getrandom::fill(&mut seed).map_err(|e| e.to_string())?;
        let pair = SigningKey::from_bytes(&seed);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        std::fs::write(&path, seed).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
        }
        println!("new key {}", path.display());
        pair
    };
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../shared/app-image/src/update_key.rs");
    std::fs::write(&out, key_source(pair.verifying_key().as_bytes())).map_err(|e| e.to_string())?;
    println!("public key written to {}", out.display());
    Ok(())
}

fn sign(input: &str, output: &str) -> Result<(), String> {
    let pair = load_key()?;
    if *pair.verifying_key().as_bytes() != app_image::UPDATE_KEY {
        return Err("this key is not the one in ../shared/app-image/src/update_key.rs; run `update-sign keygen`".into());
    }
    let image = std::fs::read(input).map_err(|e| format!("{input}: {e}"))?;
    let len = app_image::image_len(|at, buf| match image.get(at as usize..at as usize + buf.len()) {
        Some(src) => {
            buf.copy_from_slice(src);
            true
        }
        None => false,
    })
    .ok_or(format!("{input}: not an ESP-IDF image with an appended SHA-256"))?;
    if len as usize != image.len() {
        return Err(format!("{input}: {} bytes, but its segments describe {len}", image.len()));
    }
    let digest: [u8; app_image::DIGEST_LEN] = image[image.len() - app_image::DIGEST_LEN..].try_into().unwrap_or_default();
    let mut file = image;
    file.extend_from_slice(&app_image::SIGNATURE_MAGIC);
    file.extend_from_slice(&pair.sign(&app_image::signed_message(&digest)).to_bytes());
    // Same check the frame runs, for any chip revision the header allows.
    let header = app_image::Header::parse(file.first_chunk().ok_or("short")?).map_err(|e| format!("{e:?}"))?;
    let mut check = app_image::Verifier::new(u32::MAX);
    check.update(&file);
    if header.chip_id == app_image::CHIP_ID_ESP32C6 {
        check.finish_radio(&app_image::UPDATE_KEY)
    } else {
        check.finish(header.min_rev, &app_image::UPDATE_KEY)
    }
    .map_err(|e| format!("self-check failed: {e:?}"))?;
    std::fs::write(output, &file).map_err(|e| format!("{output}: {e}"))?;
    println!("signed {output} ({} bytes)", file.len());
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["keygen"] => keygen(),
        ["sign", input, output] => sign(input, output),
        _ => Err("usage: update-sign keygen | update-sign sign IN OUT".into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("update-sign: {e}");
            ExitCode::FAILURE
        }
    }
}
