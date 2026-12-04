use crate::api::api_create_period;
use crate::components::ui::badge::{Badge, BadgeVariant};
use crate::components::ui::button::{Button, ButtonSize, ButtonVariant};
use crate::components::ui::dialog::Dialog;
use crate::components::ui::icons::{
    IconAlertTriangle, IconBuilding, IconClipboardCheck, IconClipboardList, IconClock,
    IconFileCheck, IconFlaskConical, IconLayoutDashboard, IconLogOut, IconMegaphone, IconMenu,
    IconSettings, IconShieldAlert, IconShieldCheck,
};
use crate::components::ui::input::Input;
use crate::state::AppState;
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::use_location;
use shared::models::{CreatePeriodRequest, UserRole, HIRADC_FUNGSIS};

#[component]
pub fn ToastContainer() -> impl IntoView {
    let state = expect_context::<AppState>();
    view! {
        <div class="fixed top-4 right-4 z-[60] flex flex-col gap-2 max-w-xs w-full pointer-events-none no-print">
            <For
                each=move || state.toasts.get()
                key=|t| t.id
                children=move |t| {
                    let cls = if t.is_error {
                        "bg-destructive text-destructive-foreground border-destructive"
                    } else {
                        "bg-card text-foreground border-emerald-200"
                    };
                    view! {
                        <div class=format!("pointer-events-auto rounded-lg border px-4 py-3 text-sm font-medium shadow-lg {}", cls)>
                            {t.title}
                        </div>
                    }
                }
            />
        </div>
    }
}

fn is_route_active(pathname: &str, target: &str) -> bool {
    let norm = pathname.trim_end_matches('/');
    let norm_target = target.trim_end_matches('/');
    norm == norm_target
}

fn render_hiradc_icon(slug: &str, cls: &str) -> AnyView {
    let class = cls.to_string();
    match slug {
        "tata-usaha" => view! { <IconBuilding class=class /> }.into_any(),
        "pengujian" => view! { <IconFlaskConical class=class /> }.into_any(),
        "pemeriksaan" => view! { <IconClipboardCheck class=class /> }.into_any(),
        "penindakan" => view! { <IconShieldAlert class=class /> }.into_any(),
        "infokom" => view! { <IconMegaphone class=class /> }.into_any(),
        _ => view! { <IconAlertTriangle class=class /> }.into_any(),
    }
}

fn render_nav_icon(path: &str) -> AnyView {
    match path {
        "/sobat-k3/" => view! { <IconLayoutDashboard class="w-4 h-4 shrink-0" /> }.into_any(),
        "/sobat-k3/work-hours" => view! { <IconClock class="w-4 h-4 shrink-0" /> }.into_any(),
        "/sobat-k3/programs" => view! { <IconClipboardList class="w-4 h-4 shrink-0" /> }.into_any(),
        "/sobat-k3/lagging" => view! { <IconShieldCheck class="w-4 h-4 shrink-0" /> }.into_any(),
        "/sobat-k3/report" => view! { <IconFileCheck class="w-4 h-4 shrink-0" /> }.into_any(),
        _ => view! { <IconSettings class="w-4 h-4 shrink-0" /> }.into_any(),
    }
}

#[component]
pub fn AppLayout(children: Children) -> impl IntoView {
    let state = expect_context::<AppState>();
    let location = use_location();
    let mobile_menu_open = RwSignal::new(false);
    let add_year_open = RwSignal::new(false);
    let new_year_input = RwSignal::new("2028".to_string());
    let copy_from_active = RwSignal::new(true);
    let creating_year = RwSignal::new(false);

    let can_manage_master = move || {
        state
            .user
            .get()
            .map(|u| u.role.can_manage_master())
            .unwrap_or(false)
    };

    let on_select_period_change = move |ev: web_sys::Event| {
        let val = event_target_value(&ev);
        if let Some(found) = state
            .periods
            .get_untracked()
            .into_iter()
            .find(|p| p.id.to_string() == val)
        {
            state.select_period(found);
        }
    };

    let on_create_year = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        let Ok(year) = new_year_input.get_untracked().trim().parse::<i32>() else {
            state.notify("Tahun anggaran harus berupa angka valid (contoh: 2028)", true);
            return;
        };
        let Some(token) = state.token.get_untracked() else {
            return;
        };
        let copy_id = if copy_from_active.get_untracked() {
            state.active_period.get_untracked().map(|p| p.id)
        } else {
            None
        };
        creating_year.set(true);
        wasm_bindgen_futures::spawn_local(async move {
            let req = CreatePeriodRequest {
                year,
                copy_from_period_id: copy_id,
            };
            match api_create_period(&req, &token).await {
                Ok(created) => {
                    state.periods.update(|list| {
                        list.push(created.clone());
                        list.sort_by(|a, b| b.year.cmp(&a.year));
                    });
                    state.select_period(created);
                    add_year_open.set(false);
                    state.notify(format!("Tahun anggaran {} berhasil dibuat", year), false);
                }
                Err(e) => state.notify(e, true),
            }
            creating_year.set(false);
        });
    };

    let nav_items = move || {
        let is_admin = state
            .user
            .get()
            .map(|u| u.role == UserRole::Admin)
            .unwrap_or(false);
        let mut items = vec![
            ("/sobat-k3/", "Dashboard"),
            ("/sobat-k3/work-hours", "Jam Kerja"),
            ("/sobat-k3/programs", "Program TSP"),
            ("/sobat-k3/lagging", "Lagging K3L"),
            ("/sobat-k3/report", "Pengesahan"),
        ];
        if is_admin {
            items.push(("/sobat-k3/admin", "Manajemen Admin"));
        }
        items
    };

    let on_logout = Callback::new(move |_| {
        state.logout();
    });

    view! {
        <div class="min-h-screen flex flex-col md:flex-row bg-background">
            // Desktop Sidebar
            <aside class="hidden md:flex md:w-64 md:flex-col md:fixed md:inset-y-0 border-r bg-card no-print">
                <div class="flex items-center justify-between gap-2 px-4 py-4 border-b bg-card">
                    <div class="flex items-center gap-3 min-w-0">
                        <div class="h-9 w-9 rounded-lg bg-primary text-primary-foreground flex items-center justify-center shrink-0 shadow-xs">
                            <IconShieldCheck class="w-5 h-5" />
                        </div>
                        <div class="min-w-0">
                            <div class="font-bold text-sm leading-tight tracking-tight text-foreground">"SOBAT K3"</div>
                            <div class="text-[11px] text-muted-foreground truncate">"P2K3 BBPOM Bandung"</div>
                        </div>
                    </div>
                    <button
                        type="button"
                        title="Ganti Tema (Light / Dark)"
                        class="inline-flex items-center justify-center h-8 w-8 rounded-md border border-input bg-card text-xs hover:bg-accent hover:text-accent-foreground hover:border-emerald-400/50 transition-colors cursor-pointer shrink-0"
                        on:click=move |_| state.toggle_theme()
                    >
                        {move || if state.theme.get() == "dark" { "☀️" } else { "🌙" }}
                    </button>
                </div>
                <div class="px-3 pt-3 pb-2 border-b bg-muted/30 space-y-1.5">
                    <div class="flex items-center justify-between">
                        <span class="text-[11px] font-medium text-muted-foreground uppercase tracking-wider">"Tahun Anggaran"</span>
                        <Show when=can_manage_master>
                            <button
                                type="button"
                                title="Tambah Tahun Anggaran"
                                class="inline-flex items-center justify-center h-5 px-1.5 rounded border border-input bg-card text-[11px] font-medium text-foreground hover:bg-emerald-50 hover:text-emerald-800 hover:border-emerald-300 transition-colors cursor-pointer"
                                on:click=move |_| add_year_open.set(true)
                            >
                                "+ Tahun"
                            </button>
                        </Show>
                    </div>
                    <select
                        class="w-full h-8 rounded-md border border-input bg-card px-2.5 text-xs font-semibold text-foreground focus:outline-none focus:ring-2 focus:ring-ring hover:border-emerald-300 transition-colors cursor-pointer"
                        prop:value=move || state.active_period.get().map(|p| p.id.to_string()).unwrap_or_default()
                        on:change=on_select_period_change
                    >
                        <For
                            each=move || state.periods.get()
                            key=|p| p.id
                            children=move |p| {
                                let id_str = p.id.to_string();
                                let label = format!("TA {}", p.year);
                                view! { <option value=id_str>{label}</option> }
                            }
                        />
                    </select>
                </div>
                <nav class="flex-1 p-3 space-y-1 overflow-y-auto">
                    <For
                        each=nav_items
                        key=|item| item.0
                        children=move |(path, label)| {
                            let is_active = move || is_route_active(&location.pathname.get(), path);
                            view! {
                                <A href=path attr:class=move || {
                                    if is_active() {
                                        "flex items-center gap-3 rounded-md px-3 py-2 text-sm font-medium bg-primary text-primary-foreground shadow-2xs transition-colors"
                                    } else {
                                        "flex items-center gap-3 rounded-md px-3 py-2 text-sm font-medium text-muted-foreground hover:bg-accent hover:text-accent-foreground transition-colors"
                                    }
                                }>
                                    {render_nav_icon(path)}
                                    <span>{label}</span>
                                </A>
                            }
                        }
                    />
                    <div class="pt-3 pb-1 px-3">
                        <div class="text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">"HIRADC Fungsi/Bagian"</div>
                    </div>
                    {HIRADC_FUNGSIS.into_iter().map(|(slug, label)| {
                        let href = format!("/sobat-k3/hiradc/{}", slug);
                        let href_check = href.clone();
                        let is_active = move || is_route_active(&location.pathname.get(), &href_check);
                        view! {
                            <A href=href attr:class=move || {
                                if is_active() {
                                    "flex items-center gap-3 rounded-md px-3 py-2 text-sm font-medium bg-primary text-primary-foreground shadow-2xs transition-colors"
                                } else {
                                    "flex items-center gap-3 rounded-md px-3 py-2 text-sm font-medium text-muted-foreground hover:bg-accent hover:text-accent-foreground transition-colors"
                                }
                            }>
                                {render_hiradc_icon(slug, "w-4 h-4 shrink-0")}
                                <span class="truncate">{label}</span>
                            </A>
                        }
                    }).collect_view()}
                </nav>
                <div class="p-4 border-t bg-muted/20 space-y-3">
                    {move || state.user.get().map(|u| view! {
                        <div class="space-y-1.5">
                            <div class="text-sm font-semibold truncate">{u.full_name}</div>
                            <div class="text-xs text-muted-foreground truncate">{u.position_title}</div>
                            <Badge variant=BadgeVariant::Secondary>{u.role.display_name()}</Badge>
                        </div>
                    })}
                    <Button variant=ButtonVariant::Outline size=ButtonSize::Sm class="w-full" on_click=on_logout>
                        <IconLogOut class="w-3.5 h-3.5" />
                        <span>"Keluar"</span>
                    </Button>
                </div>
            </aside>

            // Mobile Top Header
            <header class="md:hidden sticky top-0 z-30 flex items-center justify-between px-4 py-3 bg-primary text-primary-foreground border-b border-border shadow-xs no-print">
                <div class="flex items-center gap-2.5">
                    <div class="h-8 w-8 rounded-lg bg-white/10 flex items-center justify-center">
                        <IconShieldCheck class="w-4 h-4 text-white" />
                    </div>
                    <div>
                        <div class="font-bold text-sm leading-tight">"Sobat K3"</div>
                        <div class="text-[10px] text-slate-300">
                            {move || format!("BBPOM Bandung • TA {}", state.active_period.get().map(|p| p.year).unwrap_or(2026))}
                        </div>
                    </div>
                </div>
                <div class="flex items-center gap-1.5">
                    <button
                        type="button"
                        title="Ganti Tema"
                        class="inline-flex items-center justify-center h-7 w-7 rounded-md bg-white/10 border border-white/15 text-xs hover:bg-emerald-600 transition-colors cursor-pointer"
                        on:click=move |_| state.toggle_theme()
                    >
                        {move || if state.theme.get() == "dark" { "☀️" } else { "🌙" }}
                    </button>
                    <select
                        class="h-7 rounded-md bg-white/10 border border-white/15 px-2 text-xs font-semibold text-primary-foreground focus:outline-none cursor-pointer"
                        prop:value=move || state.active_period.get().map(|p| p.id.to_string()).unwrap_or_default()
                        on:change=on_select_period_change
                    >
                        <For
                            each=move || state.periods.get()
                            key=|p| p.id
                            children=move |p| {
                                let id_str = p.id.to_string();
                                let label = format!("TA {}", p.year);
                                view! { <option class="text-zinc-900 bg-white" value=id_str>{label}</option> }
                            }
                        />
                    </select>
                    <button
                        type="button"
                        class="inline-flex items-center gap-1.5 rounded-md px-2.5 py-1.5 text-xs font-medium bg-white/10 hover:bg-emerald-600 transition-colors cursor-pointer"
                        on:click=move |_| mobile_menu_open.update(|v| *v = !*v)
                    >
                        <IconMenu class="w-4 h-4" />
                        <span>{move || state.user.get().map(|u| u.role.display_name()).unwrap_or("Menu")}</span>
                    </button>
                </div>
            </header>

            // Mobile Profile Drawer
            <Show when=move || mobile_menu_open.get()>
                <div class="md:hidden fixed inset-0 z-40 bg-black/40 backdrop-blur-xs no-print" on:click=move |_| mobile_menu_open.set(false)>
                    <div class="absolute right-3 top-14 w-68 rounded-xl border bg-card p-4 shadow-xl space-y-3" on:click=|ev| ev.stop_propagation()>
                        {move || state.user.get().map(|u| view! {
                            <div class="space-y-1.5 border-b pb-3">
                                <div class="font-semibold text-sm">{u.full_name}</div>
                                <div class="text-xs text-muted-foreground">{u.email}</div>
                                <Badge variant=BadgeVariant::Default>{u.role.display_name()}</Badge>
                            </div>
                        })}
                        <div class="flex flex-col gap-1">
                            <div class="px-3 pt-1 pb-0.5 text-[10px] font-semibold uppercase tracking-wider text-muted-foreground">"HIRADC Fungsi/Bagian"</div>
                            {HIRADC_FUNGSIS.into_iter().map(|(slug, label)| {
                                let href = format!("/sobat-k3/hiradc/{}", slug);
                                view! {
                                    <A href=href attr:class="flex items-center gap-2.5 px-3 py-1.5 rounded-lg text-sm hover:bg-muted" on:click=move |_| mobile_menu_open.set(false)>
                                        {render_hiradc_icon(slug, "w-4 h-4 text-primary shrink-0")}
                                        <span class="truncate">{label}</span>
                                    </A>
                                }
                            }).collect_view()}
                            <div class="border-t my-1"></div>
                            <A href="/sobat-k3/report" attr:class="flex items-center gap-2.5 px-3 py-2 rounded-lg text-sm hover:bg-muted" on:click=move |_| mobile_menu_open.set(false)>
                                <IconFileCheck class="w-4 h-4 text-primary" />
                                <span>"Pengesahan & Export"</span>
                            </A>
                            <Show when=move || state.user.get().map(|u| u.role == UserRole::Admin).unwrap_or(false)>
                                <A href="/sobat-k3/admin" attr:class="flex items-center gap-2.5 px-3 py-2 rounded-lg text-sm hover:bg-muted" on:click=move |_| mobile_menu_open.set(false)>
                                    <IconSettings class="w-4 h-4 text-primary" />
                                    <span>"Manajemen Pengguna"</span>
                                </A>
                            </Show>
                        </div>
                        <Button variant=ButtonVariant::Destructive size=ButtonSize::Sm class="w-full" on_click=on_logout>
                            <IconLogOut class="w-3.5 h-3.5" />
                            <span>"Keluar"</span>
                        </Button>
                    </div>
                </div>
            </Show>

            // Main Content Area
            <main class="flex-1 min-w-0 w-full md:pl-64 pb-24 md:pb-10 overflow-x-hidden print-full">
                <div class="max-w-7xl mx-auto px-4 py-5 sm:px-6 sm:py-6 lg:px-8 space-y-6 print-full">
                    {children()}
                </div>
            </main>

            // Mobile Bottom Navigation Bar
            <nav class="md:hidden fixed bottom-0 inset-x-0 z-30 border-t bg-card/95 backdrop-blur-md flex justify-around items-center h-16 px-2 no-print">
                <A href="/sobat-k3/" attr:class=move || if is_route_active(&location.pathname.get(), "/sobat-k3/") { "flex flex-col items-center gap-1 text-[11px] font-semibold text-primary" } else { "flex flex-col items-center gap-1 text-[11px] text-muted-foreground" }>
                    <IconLayoutDashboard class="w-5 h-5" />
                    <span>"Home"</span>
                </A>
                <A href="/sobat-k3/work-hours" attr:class=move || if is_route_active(&location.pathname.get(), "/sobat-k3/work-hours") { "flex flex-col items-center gap-1 text-[11px] font-semibold text-primary" } else { "flex flex-col items-center gap-1 text-[11px] text-muted-foreground" }>
                    <IconClock class="w-5 h-5" />
                    <span>"Jam Kerja"</span>
                </A>
                <A href="/sobat-k3/programs" attr:class=move || if is_route_active(&location.pathname.get(), "/sobat-k3/programs") { "flex flex-col items-center gap-1 text-[11px] font-semibold text-primary" } else { "flex flex-col items-center gap-1 text-[11px] text-muted-foreground" }>
                    <IconClipboardList class="w-5 h-5" />
                    <span>"TSP"</span>
                </A>
                <A href="/sobat-k3/lagging" attr:class=move || if is_route_active(&location.pathname.get(), "/sobat-k3/lagging") { "flex flex-col items-center gap-1 text-[11px] font-semibold text-primary" } else { "flex flex-col items-center gap-1 text-[11px] text-muted-foreground" }>
                    <IconShieldCheck class="w-5 h-5" />
                    <span>"Lagging"</span>
                </A>
                <A href="/sobat-k3/report" attr:class=move || if is_route_active(&location.pathname.get(), "/sobat-k3/report") { "flex flex-col items-center gap-1 text-[11px] font-semibold text-primary" } else { "flex flex-col items-center gap-1 text-[11px] text-muted-foreground" }>
                    <IconFileCheck class="w-5 h-5" />
                    <span>"Laporan"</span>
                </A>
            </nav>

            <Dialog open=add_year_open title="Tambah Tahun Anggaran">
                <form on:submit=on_create_year class="space-y-4">
                    <div class="space-y-1.5">
                        <label class="text-xs font-medium text-foreground">"Tahun Anggaran"</label>
                        <Input
                            r#type="number"
                            value=new_year_input
                            placeholder="Contoh: 2028"
                        />
                    </div>
                    <label class="flex items-start gap-2.5 text-xs text-muted-foreground cursor-pointer select-none">
                        <input
                            type="checkbox"
                            class="mt-0.5 rounded border-input"
                            prop:checked=move || copy_from_active.get()
                            on:change=move |ev| copy_from_active.set(event_target_checked(&ev))
                        />
                        <span>"Salin struktur program kerja TSP, jam kerja standar, dan indikator lagging dari tahun anggaran aktif (realisasi direset ke 0)."</span>
                    </label>
                    <div class="flex justify-end gap-2 pt-2">
                        <Button variant=ButtonVariant::Outline on_click=Callback::new(move |_| add_year_open.set(false))>
                            "Batal"
                        </Button>
                        <Button r#type="submit" disabled=Signal::derive(move || creating_year.get())>
                            {move || if creating_year.get() { "Membuat..." } else { "Buat Tahun Anggaran" }}
                        </Button>
                    </div>
                </form>
            </Dialog>
        </div>
    }
}
