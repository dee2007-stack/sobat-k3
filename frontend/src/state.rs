use gloo_storage::{LocalStorage, Storage};
use leptos::prelude::*;
use shared::models::{DocumentPeriodDto, UserDto};

const TOKEN_KEY: &str = "sobat_k3_token";
const USER_KEY: &str = "sobat_k3_user";
const PERIOD_ID_KEY: &str = "sobat_k3_period_id";
const THEME_KEY: &str = "sobat_k3_theme";

fn apply_theme_to_dom(theme: &str) {
    if let Some(el) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
    {
        if theme == "dark" {
            let _ = el.class_list().add_1("dark");
        } else {
            let _ = el.class_list().remove_1("dark");
        }
    }
}

#[derive(Clone, Debug)]
pub struct ToastMessage {
    pub id: u64,
    pub title: String,
    pub is_error: bool,
}

#[derive(Clone, Copy)]
pub struct AppState {
    pub token: RwSignal<Option<String>>,
    pub user: RwSignal<Option<UserDto>>,
    pub periods: RwSignal<Vec<DocumentPeriodDto>>,
    pub active_period: RwSignal<Option<DocumentPeriodDto>>,
    pub theme: RwSignal<String>,
    pub toasts: RwSignal<Vec<ToastMessage>>,
    pub toast_seq: RwSignal<u64>,
}

impl AppState {
    pub fn new() -> Self {
        let saved_token = LocalStorage::get::<String>(TOKEN_KEY).ok();
        let saved_user = LocalStorage::get::<UserDto>(USER_KEY).ok();
        let saved_theme = LocalStorage::get::<String>(THEME_KEY).unwrap_or_else(|_| "light".to_string());
        apply_theme_to_dom(&saved_theme);
        Self {
            token: RwSignal::new(saved_token),
            user: RwSignal::new(saved_user),
            periods: RwSignal::new(Vec::new()),
            active_period: RwSignal::new(None),
            theme: RwSignal::new(saved_theme),
            toasts: RwSignal::new(Vec::new()),
            toast_seq: RwSignal::new(0),
        }
    }

    pub fn toggle_theme(&self) {
        let next = if self.theme.get_untracked() == "dark" {
            "light".to_string()
        } else {
            "dark".to_string()
        };
        let _ = LocalStorage::set(THEME_KEY, &next);
        apply_theme_to_dom(&next);
        self.theme.set(next);
    }

    pub fn saved_period_id(&self) -> Option<String> {
        LocalStorage::get::<String>(PERIOD_ID_KEY).ok()
    }

    pub fn select_period(&self, period: DocumentPeriodDto) {
        let _ = LocalStorage::set(PERIOD_ID_KEY, period.id.to_string());
        self.active_period.set(Some(period));
    }

    pub fn set_auth(&self, token: String, user: UserDto) {
        let _ = LocalStorage::set(TOKEN_KEY, &token);
        let _ = LocalStorage::set(USER_KEY, &user);
        self.token.set(Some(token));
        self.user.set(Some(user));
    }

    pub fn logout(&self) {
        LocalStorage::delete(TOKEN_KEY);
        LocalStorage::delete(USER_KEY);
        self.token.set(None);
        self.user.set(None);
        self.periods.set(Vec::new());
        self.active_period.set(None);
    }

    pub fn notify(&self, title: impl Into<String>, is_error: bool) {
        let id = self.toast_seq.get_untracked() + 1;
        self.toast_seq.set(id);
        let msg = ToastMessage {
            id,
            title: title.into(),
            is_error,
        };
        self.toasts.update(|list| list.push(msg));
        let toasts = self.toasts;
        wasm_bindgen_futures::spawn_local(async move {
            let promise = js_sys::Promise::new(&mut |resolve, _| {
                if let Some(w) = web_sys::window() {
                    let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 3500);
                }
            });
            let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
            toasts.update(|list| list.retain(|t| t.id != id));
        });
    }
}
