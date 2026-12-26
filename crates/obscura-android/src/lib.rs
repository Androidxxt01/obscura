use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jlong, JNI_TRUE};
use jni::JNIEnv;
use obscura::{Browser, Page, StealthPlatform};
use serde::Serialize;
use tokio::sync::oneshot;

#[derive(Serialize)]
struct ApiResponse<T: Serialize> {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

impl<T: Serialize> ApiResponse<T> {
    fn success(data: T) -> String {
        serde_json::to_string(&Self {
            ok: true,
            data: Some(data),
            error: None,
        })
        .unwrap_or_else(|e| format!(r#"{{"ok":false,"error":"serialization error: {}"}}"#, e))
    }

    fn err(msg: impl Into<String>) -> String {
        serde_json::to_string(&ApiResponse::<()> {
            ok: false,
            data: None,
            error: Some(msg.into()),
        })
        .unwrap_or_else(|_| r#"{"ok":false,"error":"unknown error"}"#.to_string())
    }
}

enum Command {
    NewPage {
        reply: oneshot::Sender<Result<u64, String>>,
    },
    ClosePage {
        page_id: u64,
        reply: oneshot::Sender<Result<(), String>>,
    },
    Goto {
        page_id: u64,
        url: String,
        reply: oneshot::Sender<Result<String, String>>,
    },
    Evaluate {
        page_id: u64,
        script: String,
        reply: oneshot::Sender<Result<serde_json::Value, String>>,
    },
    Settle {
        page_id: u64,
        max_ms: u64,
        reply: oneshot::Sender<Result<(), String>>,
    },
    GetContent {
        page_id: u64,
        reply: oneshot::Sender<Result<String, String>>,
    },
    GetUrl {
        page_id: u64,
        reply: oneshot::Sender<Result<String, String>>,
    },
    GetCookies {
        reply: oneshot::Sender<Result<Vec<obscura::Cookie>, String>>,
    },
    Shutdown,
}

struct BrowserHandle {
    tx: Sender<Command>,
    thread: Option<JoinHandle<()>>,
}

impl BrowserHandle {
    fn spawn(
        stealth: bool,
        proxy: Option<String>,
        user_agent: Option<String>,
        storage_dir: Option<PathBuf>,
    ) -> Result<Self, String> {
        let (tx, rx) = mpsc::channel::<Command>();
        let (init_tx, init_rx) = std::sync::mpsc::channel::<Result<(), String>>();

        let thread = thread::Builder::new()
            .name("obscura-android-rt".to_string())
            .spawn(move || {
                let rt = match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(rt) => rt,
                    Err(e) => {
                        let _ = init_tx.send(Err(format!("tokio runtime init failed: {}", e)));
                        return;
                    }
                };

                let local = tokio::task::LocalSet::new();
                local.block_on(&rt, async move {
                    let mut builder = Browser::builder()
                        .stealth(stealth)
                        .stealth_platform(StealthPlatform::Android);

                    if let Some(p) = proxy {
                        builder = builder.proxy(p);
                    }
                    if let Some(ua) = user_agent {
                        builder = builder.user_agent(ua);
                    }
                    if let Some(dir) = storage_dir {
                        builder = builder.storage_dir(dir);
                    }

                    let browser = match builder.build() {
                        Ok(b) => b,
                        Err(e) => {
                            let _ = init_tx.send(Err(format!("browser build failed: {}", e)));
                            return;
                        }
                    };

                    let _ = init_tx.send(Ok(()));

                    let mut pages: HashMap<u64, Page> = HashMap::new();
                    let mut next_page_id: u64 = 1;

                    while let Ok(cmd) = rx.recv() {
                        match cmd {
                            Command::NewPage { reply } => {
                                match browser.new_page().await {
                                    Ok(page) => {
                                        let id = next_page_id;
                                        next_page_id += 1;
                                        pages.insert(id, page);
                                        let _ = reply.send(Ok(id));
                                    }
                                    Err(e) => {
                                        let _ = reply.send(Err(e.to_string()));
                                    }
                                }
                            }
                            Command::ClosePage { page_id, reply } => {
                                pages.remove(&page_id);
                                let _ = reply.send(Ok(()));
                            }
                            Command::Goto {
                                page_id,
                                url,
                                reply,
                            } => {
                                if let Some(page) = pages.get_mut(&page_id) {
                                    match page.goto(&url).await {
                                        Ok(()) => {
                                            let current_url = page.url();
                                            let _ = reply.send(Ok(current_url));
                                        }
                                        Err(e) => {
                                            let _ = reply.send(Err(e.to_string()));
                                        }
                                    }
                                } else {
                                    let _ = reply.send(Err(format!("page {} not found", page_id)));
                                }
                            }
                            Command::Evaluate {
                                page_id,
                                script,
                                reply,
                            } => {
                                if let Some(page) = pages.get(&page_id) {
                                    let val = page.evaluate(&script);
                                    let _ = reply.send(Ok(val));
                                } else {
                                    let _ = reply.send(Err(format!("page {} not found", page_id)));
                                }
                            }
                            Command::Settle {
                                page_id,
                                max_ms,
                                reply,
                            } => {
                                if let Some(page) = pages.get_mut(&page_id) {
                                    page.settle(max_ms).await;
                                    let _ = reply.send(Ok(()));
                                } else {
                                    let _ = reply.send(Err(format!("page {} not found", page_id)));
                                }
                            }
                            Command::GetContent { page_id, reply } => {
                                if let Some(page) = pages.get(&page_id) {
                                    let _ = reply.send(Ok(page.content()));
                                } else {
                                    let _ = reply.send(Err(format!("page {} not found", page_id)));
                                }
                            }
                            Command::GetUrl { page_id, reply } => {
                                if let Some(page) = pages.get(&page_id) {
                                    let _ = reply.send(Ok(page.url()));
                                } else {
                                    let _ = reply.send(Err(format!("page {} not found", page_id)));
                                }
                            }
                            Command::GetCookies { reply } => {
                                let cookies = browser.cookies().list();
                                let _ = reply.send(Ok(cookies));
                            }
                            Command::Shutdown => {
                                pages.clear();
                                break;
                            }
                        }
                    }
                });
            })
            .map_err(|e| format!("failed to spawn obscura runtime thread: {}", e))?;

        match init_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                tx,
                thread: Some(thread),
            }),
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(e)
            }
            Err(e) => {
                let _ = thread.join();
                Err(format!("runtime thread terminated during init: {}", e))
            }
        }
    }

    fn send_blocking<T>(&self, build_cmd: impl FnOnce(oneshot::Sender<Result<T, String>>) -> Command) -> Result<T, String> {
        let (reply_tx, reply_rx) = oneshot::channel();
        let cmd = build_cmd(reply_tx);
        self.tx
            .send(cmd)
            .map_err(|_| "browser runtime is closed".to_string())?;
        reply_rx
            .blocking_recv()
            .map_err(|_| "browser runtime dropped reply".to_string())?
    }
}

impl Drop for BrowserHandle {
    fn drop(&mut self) {
        let _ = self.tx.send(Command::Shutdown);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn get_optional_string(env: &mut JNIEnv, s: JString) -> Option<String> {
    if s.is_null() {
        return None;
    }
    env.get_string(&s)
        .ok()
        .map(|js| js.to_string_lossy().into_owned())
        .filter(|v| !v.is_empty())
}

fn get_string(env: &mut JNIEnv, s: JString) -> Result<String, String> {
    if s.is_null() {
        return Err("null string argument".to_string());
    }
    env.get_string(&s)
        .map(|js| js.to_string_lossy().into_owned())
        .map_err(|e| format!("invalid UTF-8/JNI string: {}", e))
}

fn to_jstring<'local>(env: &mut JNIEnv<'local>, s: &str) -> jni::sys::jstring {
    env.new_string(s)
        .map(|js| js.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

unsafe fn borrow_handle<'a>(handle: jlong) -> Option<&'a BrowserHandle> {
    if handle == 0 {
        None
    } else {
        Some(&*(handle as *const BrowserHandle))
    }
}

#[no_mangle]
pub extern "system" fn Java_sh_obscura_android_ObscuraNative_nativeCreateBrowser<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    stealth: jboolean,
    proxy: JString<'local>,
    user_agent: JString<'local>,
    storage_dir: JString<'local>,
) -> jlong {
    let proxy_opt = get_optional_string(&mut env, proxy);
    let ua_opt = get_optional_string(&mut env, user_agent);
    let dir_opt = get_optional_string(&mut env, storage_dir).map(PathBuf::from);
    let is_stealth = stealth == JNI_TRUE;

    match BrowserHandle::spawn(is_stealth, proxy_opt, ua_opt, dir_opt) {
        Ok(handle) => Box::into_raw(Box::new(handle)) as jlong,
        Err(err) => {
            let _ = env.throw_new("java/lang/RuntimeException", err);
            0
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_sh_obscura_android_ObscuraNative_nativeDestroyBrowser(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
) {
    if handle != 0 {
        unsafe {
            drop(Box::from_raw(handle as *mut BrowserHandle));
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_sh_obscura_android_ObscuraNative_nativeNewPage<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
) -> jni::sys::jstring {
    let Some(browser) = (unsafe { borrow_handle(handle) }) else {
        return to_jstring(&mut env, &ApiResponse::<u64>::err("invalid browser handle"));
    };
    let json = match browser.send_blocking(|reply| Command::NewPage { reply }) {
        Ok(page_id) => ApiResponse::success(page_id),
        Err(e) => ApiResponse::<u64>::err(e),
    };
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_sh_obscura_android_ObscuraNative_nativeClosePage<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    page_id: jlong,
) -> jni::sys::jstring {
    let Some(browser) = (unsafe { borrow_handle(handle) }) else {
        return to_jstring(&mut env, &ApiResponse::<()>::err("invalid browser handle"));
    };
    let json = match browser.send_blocking(|reply| Command::ClosePage {
        page_id: page_id as u64,
        reply,
    }) {
        Ok(()) => ApiResponse::success(true),
        Err(e) => ApiResponse::<bool>::err(e),
    };
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_sh_obscura_android_ObscuraNative_nativeGoto<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    page_id: jlong,
    url: JString<'local>,
) -> jni::sys::jstring {
    let Some(browser) = (unsafe { borrow_handle(handle) }) else {
        return to_jstring(&mut env, &ApiResponse::<String>::err("invalid browser handle"));
    };
    let url_str = match get_string(&mut env, url) {
        Ok(u) => u,
        Err(e) => return to_jstring(&mut env, &ApiResponse::<String>::err(e)),
    };
    let json = match browser.send_blocking(|reply| Command::Goto {
        page_id: page_id as u64,
        url: url_str,
        reply,
    }) {
        Ok(final_url) => ApiResponse::success(final_url),
        Err(e) => ApiResponse::<String>::err(e),
    };
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_sh_obscura_android_ObscuraNative_nativeEvaluate<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    page_id: jlong,
    script: JString<'local>,
) -> jni::sys::jstring {
    let Some(browser) = (unsafe { borrow_handle(handle) }) else {
        return to_jstring(&mut env, &ApiResponse::<serde_json::Value>::err("invalid browser handle"));
    };
    let script_str = match get_string(&mut env, script) {
        Ok(s) => s,
        Err(e) => return to_jstring(&mut env, &ApiResponse::<serde_json::Value>::err(e)),
    };
    let json = match browser.send_blocking(|reply| Command::Evaluate {
        page_id: page_id as u64,
        script: script_str,
        reply,
    }) {
        Ok(val) => ApiResponse::success(val),
        Err(e) => ApiResponse::<serde_json::Value>::err(e),
    };
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_sh_obscura_android_ObscuraNative_nativeSettle<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    page_id: jlong,
    max_ms: jlong,
) -> jni::sys::jstring {
    let Some(browser) = (unsafe { borrow_handle(handle) }) else {
        return to_jstring(&mut env, &ApiResponse::<bool>::err("invalid browser handle"));
    };
    let json = match browser.send_blocking(|reply| Command::Settle {
        page_id: page_id as u64,
        max_ms: max_ms.max(0) as u64,
        reply,
    }) {
        Ok(()) => ApiResponse::success(true),
        Err(e) => ApiResponse::<bool>::err(e),
    };
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_sh_obscura_android_ObscuraNative_nativeGetContent<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    page_id: jlong,
) -> jni::sys::jstring {
    let Some(browser) = (unsafe { borrow_handle(handle) }) else {
        return to_jstring(&mut env, &ApiResponse::<String>::err("invalid browser handle"));
    };
    let json = match browser.send_blocking(|reply| Command::GetContent {
        page_id: page_id as u64,
        reply,
    }) {
        Ok(html) => ApiResponse::success(html),
        Err(e) => ApiResponse::<String>::err(e),
    };
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_sh_obscura_android_ObscuraNative_nativeGetUrl<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    page_id: jlong,
) -> jni::sys::jstring {
    let Some(browser) = (unsafe { borrow_handle(handle) }) else {
        return to_jstring(&mut env, &ApiResponse::<String>::err("invalid browser handle"));
    };
    let json = match browser.send_blocking(|reply| Command::GetUrl {
        page_id: page_id as u64,
        reply,
    }) {
        Ok(url) => ApiResponse::success(url),
        Err(e) => ApiResponse::<String>::err(e),
    };
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_sh_obscura_android_ObscuraNative_nativeGetCookies<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
) -> jni::sys::jstring {
    let Some(browser) = (unsafe { borrow_handle(handle) }) else {
        return to_jstring(&mut env, &ApiResponse::<Vec<obscura::Cookie>>::err("invalid browser handle"));
    };
    let json = match browser.send_blocking(|reply| Command::GetCookies { reply }) {
        Ok(cookies) => ApiResponse::success(cookies),
        Err(e) => ApiResponse::<Vec<obscura::Cookie>>::err(e),
    };
    to_jstring(&mut env, &json)
}
