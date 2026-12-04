use crate::api::api_login;
use crate::components::ui::button::Button;
use crate::components::ui::card::{Card, CardContent, CardHeader, CardTitle};
use crate::components::ui::icons::IconShieldCheck;
use crate::components::ui::input::{Input, Label};
use crate::state::AppState;
use leptos::prelude::*;
use shared::models::LoginRequest;

#[component]
pub fn LoginPage() -> impl IntoView {
    let state = expect_context::<AppState>();
    let username = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let loading = RwSignal::new(false);
    let error_msg = RwSignal::new(Option::<String>::None);
    let show_local = RwSignal::new(false);

    let on_submit = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        let u = username.get_untracked();
        let p = password.get_untracked();
        if u.trim().is_empty() || p.is_empty() {
            error_msg.set(Some("Username dan password wajib diisi".to_string()));
            return;
        }
        loading.set(true);
        error_msg.set(None);
        wasm_bindgen_futures::spawn_local(async move {
            let req = LoginRequest {
                username: u,
                password: p,
            };
            match api_login(&req).await {
                Ok(res) => {
                    state.set_auth(res.token, res.user);
                    state.notify("Berhasil masuk ke Sobat K3", false);
                }
                Err(e) => {
                    error_msg.set(Some(e));
                }
            }
            loading.set(false);
        });
    };

    view! {
        <div class="min-h-screen flex items-center justify-center bg-background p-4">
            <Card class="w-full max-w-md shadow-lg border-border">
                <CardHeader class="text-center space-y-2 pb-2">
                    <div class="mx-auto h-12 w-12 rounded-xl bg-primary text-primary-foreground flex items-center justify-center shadow-md">
                        <IconShieldCheck class="w-6 h-6" />
                    </div>
                    <CardTitle class="text-xl pt-1">"Sobat K3 — BBPOM di Bandung"</CardTitle>
                    <p class="text-xs text-muted-foreground">
                        "Sistem Rencana & Program Kerja K3L / P2K3 BBPOM di Bandung"
                    </p>
                </CardHeader>
                <CardContent class="pt-3 space-y-4">
                    <a
                        href="https://bpombandung.services/geulis/login/sobatk3Redirect"
                        class="w-full inline-flex items-center justify-center gap-2 rounded-lg bg-primary px-4 py-2.5 text-sm font-semibold text-primary-foreground shadow hover:opacity-95 transition"
                    >
                        <IconShieldCheck class="w-4 h-4" />
                        <span>"Masuk dengan SSO Geulis"</span>
                    </a>

                    <div class="relative">
                        <div class="absolute inset-0 flex items-center">
                            <span class="w-full border-t" />
                        </div>
                        <div class="relative flex justify-center text-[11px] uppercase">
                            <button
                                type="button"
                                class="bg-card px-2 text-muted-foreground hover:text-foreground cursor-pointer"
                                on:click=move |_| show_local.update(|v| *v = !*v)
                            >
                                {move || if show_local.get() { "Tutup Login Lokal" } else { "Login Lokal (Admin / Darurat)" }}
                            </button>
                        </div>
                    </div>

                    <Show when=move || show_local.get()>
                        <form on:submit=on_submit class="space-y-4 pt-1">
                            <Show when=move || error_msg.get().is_some()>
                                <div class="rounded-lg bg-red-50 border border-red-200 px-3.5 py-2.5 text-xs text-red-700">
                                    {move || error_msg.get().unwrap_or_default()}
                                </div>
                            </Show>
                            <div class="space-y-1.5">
                                <Label>"Username atau Email"</Label>
                                <Input value=username placeholder="contoh: admin / ketua_k3" />
                            </div>
                            <div class="space-y-1.5">
                                <Label>"Password"</Label>
                                <Input value=password r#type="password" placeholder="••••••••" />
                            </div>
                            <Button r#type="submit" class="w-full" disabled=Signal::derive(move || loading.get())>
                                {move || if loading.get() { "Memproses..." } else { "Masuk ke Sistem" }}
                            </Button>
                        </form>
                    </Show>
                </CardContent>
            </Card>
        </div>
    }
}
