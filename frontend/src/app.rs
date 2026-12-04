use crate::api::{api_list_periods, api_sso_login};
use crate::components::layout::{AppLayout, ToastContainer};
use crate::pages::admin_users::AdminUsersPage;
use crate::pages::dashboard::DashboardPage;
use crate::pages::hiradc::HiradcPage;
use crate::pages::lagging::LaggingPage;
use crate::pages::login::LoginPage;
use crate::pages::programs::ProgramsPage;
use crate::pages::report::ReportPage;
use crate::pages::work_hours::WorkHoursPage;
use crate::state::AppState;
use leptos::prelude::*;
use leptos_router::components::{Route, Router, Routes};
use leptos_router::path;
use wasm_bindgen::JsValue;

#[component]
pub fn App() -> impl IntoView {
    let state = AppState::new();
    provide_context(state);

    let sso_processing = RwSignal::new(false);

    Effect::new(move |_| {
        let Some(window) = web_sys::window() else {
            return;
        };
        let pathname = window.location().pathname().unwrap_or_default();
        if pathname.ends_with("/sso-logout") || pathname.ends_with("/sso-logout/") {
            state.logout();
            if let Ok(history) = window.history() {
                let _ = history.replace_state_with_url(&JsValue::NULL, "", Some("/sobat-k3/"));
            }
            state.notify("Anda telah keluar dari sesi SSO Geulis", false);
            return;
        }

        if pathname.ends_with("/sso-login") || pathname.ends_with("/sso-login/") {
            let search = window.location().search().unwrap_or_default();
            let sso_token = web_sys::UrlSearchParams::new_with_str(&search)
                .ok()
                .and_then(|p| p.get("token"))
                .unwrap_or_default();

            if let Ok(history) = window.history() {
                let _ = history.replace_state_with_url(&JsValue::NULL, "", Some("/sobat-k3/"));
            }

            if sso_token.trim().is_empty() {
                state.notify("Token SSO Geulis tidak ditemukan", true);
                return;
            }

            sso_processing.set(true);
            wasm_bindgen_futures::spawn_local(async move {
                match api_sso_login(&sso_token).await {
                    Ok(res) => {
                        state.set_auth(res.token, res.user);
                        state.notify("Berhasil masuk melalui SSO Geulis", false);
                    }
                    Err(e) => {
                        state.notify(format!("Login SSO gagal: {}", e), true);
                    }
                }
                sso_processing.set(false);
            });
        }
    });

    Effect::new(move |_| {
        let Some(token) = state.token.get() else {
            return;
        };
        if state.active_period.get_untracked().is_some() {
            return;
        }
        wasm_bindgen_futures::spawn_local(async move {
            match api_list_periods(&token).await {
                Ok(list) => {
                    state.periods.set(list.clone());
                    let saved_id = state.saved_period_id();
                    let chosen = saved_id
                        .and_then(|sid| list.iter().find(|p| p.id.to_string() == sid).cloned())
                        .or_else(|| list.iter().find(|p| p.year == 2026).cloned())
                        .or_else(|| list.into_iter().next());
                    if let Some(p) = chosen {
                        state.select_period(p);
                    }
                }
                Err(e) => {
                    if e.contains("401") || e.contains("Token") {
                        state.logout();
                    }
                }
            }
        });
    });

    view! {
        <ToastContainer />
        <Show
            when=move || !sso_processing.get()
            fallback=|| view! {
                <div class="min-h-screen flex items-center justify-center bg-background p-4">
                    <div class="text-sm text-muted-foreground">"Memverifikasi sesi SSO Geulis..."</div>
                </div>
            }
        >
            <Show
                when=move || state.token.get().is_some()
                fallback=|| view! { <LoginPage /> }
            >
            <Router>
                <AppLayout>
                    <Routes fallback=|| view! { <DashboardPage /> }>
                        <Route path=path!("/sobat-k3") view=DashboardPage />
                        <Route path=path!("/sobat-k3/") view=DashboardPage />
                        <Route path=path!("/sobat-k3/work-hours") view=WorkHoursPage />
                        <Route path=path!("/sobat-k3/programs") view=ProgramsPage />
                        <Route path=path!("/sobat-k3/lagging") view=LaggingPage />
                        <Route path=path!("/sobat-k3/hiradc/:fungsi") view=HiradcPage />
                        <Route path=path!("/sobat-k3/report") view=ReportPage />
                        <Route path=path!("/sobat-k3/admin") view=AdminUsersPage />
                    </Routes>
                </AppLayout>
            </Router>
            </Show>
        </Show>
    }
}
