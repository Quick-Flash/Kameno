/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Hands a downloaded update of this app to Android's installer, which asks
//! the user and refuses an app signed with another key.
#![allow(unsafe_code)]

use std::path::PathBuf;
use std::sync::OnceLock;

use jni::objects::{Global, JObject, JString, JValue};
use jni::{Env, JavaVM, jni_sig, jni_str};
use zgui::app::AndroidApp;
use zgui::app::android::document;

static APP: OnceLock<AndroidApp> = OnceLock::new();

/// Also drops the last update: it is installed, or a newer one may be out.
pub fn init(app: &AndroidApp) {
    if let Some(files) = app.internal_data_path() {
        let _ = std::fs::remove_file(files.join("zgui-shared/kameno-update.apk"));
    }
    let _ = APP.set(app.clone());
}

/// Where the update goes: the installer reads it through `ZguiFiles`.
pub fn file() -> Result<PathBuf, String> {
    let dir = document::shared_dir()?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("kameno-update.apk"))
}

/// Open the installer with [`file`]; `false` if the user must first allow
/// this app to install, for which the phone's settings open.
pub fn open() -> Result<bool, String> {
    let app = APP.get().ok_or("The app has no window")?;
    // SAFETY: the VM lives as long as the process.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| {
        let raw = app.activity_as_ptr().cast();
        // SAFETY: borrows the reference `app` owns.
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
        let opened = start(env, activity.as_ref());
        if opened.is_err() {
            env.exception_clear();
        }
        opened
    })
    .map_err(|e: jni::errors::Error| format!("Could not open the installer: {e}"))
}

fn start(env: &mut Env, activity: &JObject) -> jni::errors::Result<bool> {
    const GRANT_READ: i32 = 1;
    let package = env.call_method(activity, jni_str!("getPackageName"), jni_sig!("()Ljava/lang/String;"), &[])?.l()?;
    let package = env.cast_local::<JString>(package)?.try_to_string(env)?;
    let manager = env
        .call_method(activity, jni_str!("getPackageManager"), jni_sig!("()Landroid/content/pm/PackageManager;"), &[])?
        .l()?;
    let allowed = env.call_method(&manager, jni_str!("canRequestPackageInstalls"), jni_sig!("()Z"), &[])?.z()?;
    let (action, uri) = if allowed {
        ("android.intent.action.INSTALL_PACKAGE", format!("content://{package}.zgui.files/kameno-update.apk"))
    } else {
        ("android.settings.MANAGE_UNKNOWN_APP_SOURCES", format!("package:{package}"))
    };
    let (action, uri) = (JString::from_str(env, action)?, JString::from_str(env, uri)?);
    let uri = env
        .call_static_method(
            jni_str!("android/net/Uri"),
            jni_str!("parse"),
            jni_sig!("(Ljava/lang/String;)Landroid/net/Uri;"),
            &[JValue::Object(uri.as_ref())],
        )?
        .l()?;
    let intent = env.new_object(
        jni_str!("android/content/Intent"),
        jni_sig!("(Ljava/lang/String;Landroid/net/Uri;)V"),
        &[JValue::Object(action.as_ref()), JValue::Object(&uri)],
    )?;
    if allowed {
        env.call_method(&intent, jni_str!("addFlags"), jni_sig!("(I)Landroid/content/Intent;"), &[JValue::Int(GRANT_READ)])?;
    }
    env.call_method(activity, jni_str!("startActivity"), jni_sig!("(Landroid/content/Intent;)V"), &[JValue::Object(&intent)])?;
    Ok(allowed)
}
