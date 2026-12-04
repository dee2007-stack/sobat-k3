use crate::api::{
    api_create_hiradc, api_delete_hiradc, api_list_hiradc, api_update_hiradc, api_verify_hiradc,
    download_hiradc_xlsx,
};
use crate::components::ui::badge::{Badge, BadgeVariant};
use crate::components::ui::button::{Button, ButtonSize, ButtonVariant};
use crate::components::ui::card::{Card, CardContent};
use crate::components::ui::dialog::Dialog;
use crate::components::ui::icons::{
    IconAlertTriangle, IconCheckCircle, IconDownload, IconPencil, IconPlus, IconSearch, IconTrash,
};
use crate::components::ui::input::{Input, Label, Textarea};
use crate::state::AppState;
use leptos::prelude::*;
use leptos_router::hooks::use_params_map;
use shared::formulas::{calculate_hiradc_level, calculate_hiradc_tr};
use shared::models::{hiradc_fungsi_label, HiradcItemDto, UpsertHiradcItemRequest};
use std::collections::BTreeSet;

fn item_to_req(item: &HiradcItemDto) -> UpsertHiradcItemRequest {
    UpsertHiradcItemRequest {
        bag: item.bag.clone(),
        item_no: item.item_no.clone(),
        akt: item.akt.clone(),
        frek: item.frek.clone(),
        sub: item.sub.clone(),
        bhy: item.bhy.clone(),
        fak: item.fak.clone(),
        sbr: item.sbr.clone(),
        kk3: item.kk3.clone(),
        klain: item.klain.clone(),
        dar: item.dar.clone(),
        pk3: item.pk3.clone(),
        plain: item.plain.clone(),
        p: item.p,
        s: item.s,
        elim: item.elim.clone(),
        subs: item.subs.clone(),
        rek: item.rek.clone(),
        adm: item.adm.clone(),
        apd: item.apd.clone(),
        r#ref: item.r#ref.clone(),
        biaya: item.biaya.clone(),
        due: item.due.clone(),
        eff: item.eff.clone(),
        pic: item.pic.clone(),
        tamb: item.tamb.clone(),
        tsp: item.tsp.clone(),
        p2: item.p2,
        s2: item.s2,
        ket: item.ket.clone(),
        usulan: item.usulan,
        sort_order: item.sort_order,
    }
}

fn level_badge_class(lv: &str) -> &'static str {
    match lv {
        "High" => "bg-red-100 text-red-800 dark:bg-red-950/70 dark:text-red-300",
        "Medium" => "bg-amber-100 text-amber-800 dark:bg-amber-950/70 dark:text-amber-300",
        "Low" => "bg-emerald-100 text-emerald-800 dark:bg-emerald-950/70 dark:text-emerald-300",
        _ => "text-muted-foreground",
    }
}

fn matrix_cell_class(lv: &str, count: usize, selected: bool) -> String {
    let bg = match lv {
        "High" => "bg-red-200 hover:bg-red-300 text-red-950",
        "Medium" => "bg-amber-200 hover:bg-amber-300 text-amber-950",
        _ => "bg-emerald-200 hover:bg-emerald-300 text-emerald-950",
    };
    let opacity = if count == 0 { "opacity-45 font-normal" } else { "font-bold" };
    let ring = if selected {
        "ring-2 ring-white ring-offset-2 ring-offset-emerald-900"
    } else {
        ""
    };
    format!(
        "h-9 w-10 sm:w-11 rounded text-xs transition-all cursor-pointer flex items-center justify-center {} {} {}",
        bg, opacity, ring
    )
}

fn parse_score_str(val: &str) -> Option<i32> {
    val.trim().parse::<i32>().ok().filter(|&x| (1..=5).contains(&x))
}

#[component]
pub fn HiradcPage() -> impl IntoView {
    let state = expect_context::<AppState>();
    let params = use_params_map();

    let fungsi_slug = Memo::new(move |_| {
        params
            .read()
            .get("fungsi")
            .unwrap_or_else(|| "tata-usaha".to_string())
    });

    let fungsi_label = Memo::new(move |_| {
        hiradc_fungsi_label(&fungsi_slug.get()).unwrap_or("Bagian Tata Usaha")
    });

    let items = RwSignal::new(Vec::<HiradcItemDto>::new());
    let loading = RwSignal::new(true);

    // Filter & Matrix State
    let matrix_mode = RwSignal::new("awal".to_string()); // "awal" | "sisa"
    let filter_cell = RwSignal::new(Option::<(i32, i32)>::None);
    let filter_q = RwSignal::new(String::new());
    let filter_bag = RwSignal::new(String::new());
    let filter_lv = RwSignal::new(String::new());

    // Column group visibility
    let show_id = RwSignal::new(true);
    let show_ext = RwSignal::new(false);
    let show_awal = RwSignal::new(true);
    let show_ctl = RwSignal::new(true);
    let show_tl = RwSignal::new(true);
    let show_sisa = RwSignal::new(true);

    // Edit / Create Modal
    let modal_open = RwSignal::new(false);
    let editing_id = RwSignal::new(Option::<String>::None);
    let saving = RwSignal::new(false);
    let f_no = RwSignal::new(String::new());
    let f_bag = RwSignal::new(String::new());
    let f_akt = RwSignal::new(String::new());
    let f_frek = RwSignal::new(String::new());
    let f_sub = RwSignal::new(String::new());
    let f_bhy = RwSignal::new(String::new());
    let f_fak = RwSignal::new(String::new());
    let f_sbr = RwSignal::new(String::new());
    let f_kk3 = RwSignal::new(String::new());
    let f_klain = RwSignal::new(String::new());
    let f_dar = RwSignal::new(String::new());
    let f_pk3 = RwSignal::new(String::new());
    let f_plain = RwSignal::new(String::new());
    let f_p = RwSignal::new(String::new());
    let f_s = RwSignal::new(String::new());
    let f_elim = RwSignal::new(String::new());
    let f_subs = RwSignal::new(String::new());
    let f_rek = RwSignal::new(String::new());
    let f_adm = RwSignal::new(String::new());
    let f_apd = RwSignal::new(String::new());
    let f_ref = RwSignal::new(String::new());
    let f_biaya = RwSignal::new(String::new());
    let f_due = RwSignal::new(String::new());
    let f_eff = RwSignal::new(String::new());
    let f_pic = RwSignal::new(String::new());
    let f_tamb = RwSignal::new(String::new());
    let f_tsp = RwSignal::new(String::new());
    let f_p2 = RwSignal::new(String::new());
    let f_s2 = RwSignal::new(String::new());
    let f_ket = RwSignal::new(String::new());
    let f_usulan = RwSignal::new(false);
    let f_sort_order = RwSignal::new(0i32);

    let load_data = move || {
        let Some(token) = state.token.get() else {
            return;
        };
        let Some(period) = state.active_period.get() else {
            return;
        };
        let slug = fungsi_slug.get();
        loading.set(true);
        filter_cell.set(None);
        filter_bag.set(String::new());
        filter_lv.set(String::new());
        filter_q.set(String::new());
        wasm_bindgen_futures::spawn_local(async move {
            match api_list_hiradc(&period.id.to_string(), &slug, &token).await {
                Ok(list) => items.set(list),
                Err(e) => state.notify(e, true),
            }
            loading.set(false);
        });
    };

    Effect::new(move |_| {
        load_data();
    });

    let open_create = move |_| {
        editing_id.set(None);
        let default_bag = if filter_bag.get_untracked().is_empty() {
            fungsi_label.get_untracked().to_string()
        } else {
            filter_bag.get_untracked()
        };
        f_no.set(String::new());
        f_bag.set(default_bag);
        f_akt.set(String::new());
        f_frek.set("Rutin - setiap hari".to_string());
        f_sub.set(String::new());
        f_bhy.set(String::new());
        f_fak.set(String::new());
        f_sbr.set(String::new());
        f_kk3.set(String::new());
        f_klain.set(String::new());
        f_dar.set(String::new());
        f_pk3.set(String::new());
        f_plain.set(String::new());
        f_p.set(String::new());
        f_s.set(String::new());
        f_elim.set(String::new());
        f_subs.set(String::new());
        f_rek.set(String::new());
        f_adm.set(String::new());
        f_apd.set(String::new());
        f_ref.set(String::new());
        f_biaya.set(String::new());
        f_due.set(String::new());
        f_eff.set(String::new());
        f_pic.set(String::new());
        f_tamb.set(String::new());
        f_tsp.set(String::new());
        f_p2.set(String::new());
        f_s2.set(String::new());
        f_ket.set(String::new());
        f_usulan.set(false);
        f_sort_order.set(0);
        modal_open.set(true);
    };

    let open_edit = move |item: HiradcItemDto| {
        editing_id.set(Some(item.id.to_string()));
        f_no.set(item.item_no);
        f_bag.set(item.bag);
        f_akt.set(item.akt);
        f_frek.set(item.frek);
        f_sub.set(item.sub);
        f_bhy.set(item.bhy);
        f_fak.set(item.fak);
        f_sbr.set(item.sbr);
        f_kk3.set(item.kk3);
        f_klain.set(item.klain);
        f_dar.set(item.dar);
        f_pk3.set(item.pk3);
        f_plain.set(item.plain);
        f_p.set(item.p.map(|v| v.to_string()).unwrap_or_default());
        f_s.set(item.s.map(|v| v.to_string()).unwrap_or_default());
        f_elim.set(item.elim);
        f_subs.set(item.subs);
        f_rek.set(item.rek);
        f_adm.set(item.adm);
        f_apd.set(item.apd);
        f_ref.set(item.r#ref);
        f_biaya.set(item.biaya);
        f_due.set(item.due);
        f_eff.set(item.eff);
        f_pic.set(item.pic);
        f_tamb.set(item.tamb);
        f_tsp.set(item.tsp);
        f_p2.set(item.p2.map(|v| v.to_string()).unwrap_or_default());
        f_s2.set(item.s2.map(|v| v.to_string()).unwrap_or_default());
        f_ket.set(item.ket);
        f_usulan.set(item.usulan);
        f_sort_order.set(item.sort_order);
        modal_open.set(true);
    };

    let save_modal = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        let Some(token) = state.token.get_untracked() else {
            return;
        };
        let Some(period) = state.active_period.get_untracked() else {
            return;
        };
        let slug = fungsi_slug.get_untracked();
        let req = UpsertHiradcItemRequest {
            bag: f_bag.get_untracked(),
            item_no: f_no.get_untracked(),
            akt: f_akt.get_untracked(),
            frek: f_frek.get_untracked(),
            sub: f_sub.get_untracked(),
            bhy: f_bhy.get_untracked(),
            fak: f_fak.get_untracked(),
            sbr: f_sbr.get_untracked(),
            kk3: f_kk3.get_untracked(),
            klain: f_klain.get_untracked(),
            dar: f_dar.get_untracked(),
            pk3: f_pk3.get_untracked(),
            plain: f_plain.get_untracked(),
            p: parse_score_str(&f_p.get_untracked()),
            s: parse_score_str(&f_s.get_untracked()),
            elim: f_elim.get_untracked(),
            subs: f_subs.get_untracked(),
            rek: f_rek.get_untracked(),
            adm: f_adm.get_untracked(),
            apd: f_apd.get_untracked(),
            r#ref: f_ref.get_untracked(),
            biaya: f_biaya.get_untracked(),
            due: f_due.get_untracked(),
            eff: f_eff.get_untracked(),
            pic: f_pic.get_untracked(),
            tamb: f_tamb.get_untracked(),
            tsp: f_tsp.get_untracked(),
            p2: parse_score_str(&f_p2.get_untracked()),
            s2: parse_score_str(&f_s2.get_untracked()),
            ket: f_ket.get_untracked(),
            usulan: f_usulan.get_untracked(),
            sort_order: f_sort_order.get_untracked(),
        };

        let eid = editing_id.get_untracked();
        saving.set(true);
        wasm_bindgen_futures::spawn_local(async move {
            let res = if let Some(id) = eid {
                api_update_hiradc(&id, &req, &token).await
            } else {
                api_create_hiradc(&period.id.to_string(), &slug, &req, &token).await
            };
            match res {
                Ok(saved) => {
                    items.update(|list| {
                        if let Some(pos) = list.iter().position(|x| x.id == saved.id) {
                            list[pos] = saved;
                        } else {
                            list.push(saved);
                        }
                    });
                    modal_open.set(false);
                    state.notify("Data HIRADC berhasil disimpan", false);
                }
                Err(e) => state.notify(e, true),
            }
            saving.set(false);
        });
    };

    let update_ps_inline = move |item: HiradcItemDto, field: &'static str, new_val: Option<i32>| {
        let Some(token) = state.token.get_untracked() else {
            return;
        };
        let mut req = item_to_req(&item);
        match field {
            "p" => req.p = new_val,
            "s" => req.s = new_val,
            "p2" => req.p2 = new_val,
            "s2" => req.s2 = new_val,
            _ => {}
        }
        let id = item.id.to_string();
        wasm_bindgen_futures::spawn_local(async move {
            match api_update_hiradc(&id, &req, &token).await {
                Ok(updated) => {
                    items.update(|list| {
                        if let Some(pos) = list.iter().position(|x| x.id == updated.id) {
                            list[pos] = updated;
                        }
                    });
                }
                Err(e) => state.notify(e, true),
            }
        });
    };

    let verify_item = move |id: String| {
        let Some(token) = state.token.get_untracked() else {
            return;
        };
        wasm_bindgen_futures::spawn_local(async move {
            match api_verify_hiradc(&id, &token).await {
                Ok(updated) => {
                    items.update(|list| {
                        if let Some(pos) = list.iter().position(|x| x.id == updated.id) {
                            list[pos] = updated;
                        }
                    });
                    state.notify("Nilai risiko ditandai terverifikasi", false);
                }
                Err(e) => state.notify(e, true),
            }
        });
    };

    let clone_item = move |item: HiradcItemDto| {
        let Some(token) = state.token.get_untracked() else {
            return;
        };
        let Some(period) = state.active_period.get_untracked() else {
            return;
        };
        let slug = fungsi_slug.get_untracked();
        let mut req = item_to_req(&item);
        req.sort_order = item.sort_order + 1;
        req.sub = format!("{} (Salinan)", item.sub);
        wasm_bindgen_futures::spawn_local(async move {
            match api_create_hiradc(&period.id.to_string(), &slug, &req, &token).await {
                Ok(created) => {
                    items.update(|list| list.push(created));
                    state.notify("Baris berhasil disalin", false);
                }
                Err(e) => state.notify(e, true),
            }
        });
    };

    let delete_item = move |id: String| {
        let Some(token) = state.token.get_untracked() else {
            return;
        };
        wasm_bindgen_futures::spawn_local(async move {
            match api_delete_hiradc(&id, &token).await {
                Ok(_) => {
                    items.update(|list| list.retain(|x| x.id.to_string() != id));
                    state.notify("Baris HIRADC dihapus", false);
                }
                Err(e) => state.notify(e, true),
            }
        });
    };

    let on_export_xlsx = Callback::new(move |_| {
        let Some(token) = state.token.get_untracked() else {
            return;
        };
        let Some(period) = state.active_period.get_untracked() else {
            return;
        };
        let slug = fungsi_slug.get_untracked();
        wasm_bindgen_futures::spawn_local(async move {
            if let Err(e) = download_hiradc_xlsx(&period.id.to_string(), &slug, period.year, &token).await {
                state.notify(e, true);
            }
        });
    });

    let distinct_bags = Memo::new(move |_| {
        let set: BTreeSet<String> = items
            .get()
            .into_iter()
            .map(|r| r.bag)
            .filter(|b| !b.trim().is_empty())
            .collect();
        set.into_iter().collect::<Vec<_>>()
    });

    let filtered_items = Memo::new(move |_| {
        let q = filter_q.get().trim().to_lowercase();
        let bag = filter_bag.get();
        let lv = filter_lv.get();
        let cell = filter_cell.get();
        let mode = matrix_mode.get();

        items
            .get()
            .into_iter()
            .filter(|r| {
                if !bag.is_empty() && r.bag != bag {
                    return false;
                }
                if lv == "none" {
                    if !r.lv.is_empty() {
                        return false;
                    }
                } else if lv == "usul" {
                    if !r.usulan {
                        return false;
                    }
                } else if !lv.is_empty() && r.lv != lv {
                    return false;
                }
                if let Some((cp, cs)) = cell {
                    let (rp, rs) = if mode == "awal" { (r.p, r.s) } else { (r.p2, r.s2) };
                    if rp != Some(cp) || rs != Some(cs) {
                        return false;
                    }
                }
                if !q.is_empty() {
                    let hay = format!(
                        "{} {} {} {} {} {} {} {} {}",
                        r.bag, r.akt, r.sub, r.bhy, r.fak, r.sbr, r.pic, r.rek, r.adm
                    )
                    .to_lowercase();
                    if !hay.contains(&q) {
                        return false;
                    }
                }
                true
            })
            .collect::<Vec<_>>()
    });

    view! {
        <div class="space-y-5">
            // Top Banner & 5x5 Risk Matrix
            <div class="rounded-xl bg-emerald-900 dark:bg-emerald-950 text-white p-5 sm:p-6 shadow-sm border border-emerald-800">
                <div class="flex flex-col lg:flex-row lg:items-start lg:justify-between gap-6">
                    <div class="space-y-4 flex-1 min-w-0">
                        <div>
                            <div class="inline-flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-emerald-200 mb-1">
                                <span>"Register HIRADC • K3L BBPOM Bandung"</span>
                            </div>
                            <h1 class="text-2xl sm:text-3xl font-extrabold tracking-tight text-white">
                                {move || format!("HIRADC {}", fungsi_label.get())}
                            </h1>
                            <p class="text-xs sm:text-sm text-emerald-100/80 mt-1">
                                {move || {
                                    let yr = state.active_period.get().map(|p| p.year).unwrap_or(2026);
                                    format!("Tahun Anggaran {} • Matriks acuan P2K3 (Low 1–4, Medium 5–12, High 15–25)", yr)
                                }}
                            </p>
                        </div>

                        // Summary Metric Cards
                        <div class="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-6 gap-2.5">
                            {move || {
                                let all = items.get();
                                let total = all.len();
                                let hi = all.iter().filter(|r| r.lv == "High").count();
                                let md = all.iter().filter(|r| r.lv == "Medium").count();
                                let lo = all.iter().filter(|r| r.lv == "Low").count();
                                let done = all.iter().filter(|r| !r.lv.is_empty()).count();
                                let usul = all.iter().filter(|r| r.usulan).count();
                                let sisa = all.iter().filter(|r| !r.lv2.is_empty()).count();
                                view! {
                                    <div class="rounded-lg bg-white/10 border border-white/15 px-3 py-2">
                                        <div class="text-xl font-extrabold text-red-300 tabular-nums">{hi}</div>
                                        <div class="text-[11px] text-emerald-100/80">"High Risk"</div>
                                    </div>
                                    <div class="rounded-lg bg-white/10 border border-white/15 px-3 py-2">
                                        <div class="text-xl font-extrabold text-amber-200 tabular-nums">{md}</div>
                                        <div class="text-[11px] text-emerald-100/80">"Medium Risk"</div>
                                    </div>
                                    <div class="rounded-lg bg-white/10 border border-white/15 px-3 py-2">
                                        <div class="text-xl font-extrabold text-emerald-200 tabular-nums">{lo}</div>
                                        <div class="text-[11px] text-emerald-100/80">"Low Risk"</div>
                                    </div>
                                    <div class="rounded-lg bg-white/10 border border-white/15 px-3 py-2">
                                        <div class="text-xl font-extrabold text-white tabular-nums">{format!("{}/{}", done, total)}</div>
                                        <div class="text-[11px] text-emerald-100/80">"Sudah Dinilai"</div>
                                    </div>
                                    <div class="rounded-lg bg-white/10 border border-white/15 px-3 py-2">
                                        <div class="text-xl font-extrabold text-yellow-200 tabular-nums">{usul}</div>
                                        <div class="text-[11px] text-emerald-100/80">"Nilai Usulan"</div>
                                    </div>
                                    <div class="rounded-lg bg-white/10 border border-white/15 px-3 py-2">
                                        <div class="text-xl font-extrabold text-white tabular-nums">{sisa}</div>
                                        <div class="text-[11px] text-emerald-100/80">"Risiko Sisa"</div>
                                    </div>
                                }
                            }}
                        </div>
                    </div>

                    // 5x5 Interactive Risk Matrix
                    <div class="space-y-2 shrink-0">
                        <div class="flex items-center justify-between gap-2">
                            <div class="inline-flex rounded-lg border border-white/25 overflow-hidden text-xs font-semibold">
                                <button
                                    type="button"
                                    class=move || if matrix_mode.get() == "awal" { "px-2.5 py-1 bg-white text-emerald-950 cursor-pointer" } else { "px-2.5 py-1 text-white hover:bg-white/10 cursor-pointer" }
                                    on:click=move |_| { matrix_mode.set("awal".to_string()); filter_cell.set(None); }
                                >
                                    "Risiko Awal"
                                </button>
                                <button
                                    type="button"
                                    class=move || if matrix_mode.get() == "sisa" { "px-2.5 py-1 bg-white text-emerald-950 cursor-pointer" } else { "px-2.5 py-1 text-white hover:bg-white/10 cursor-pointer" }
                                    on:click=move |_| { matrix_mode.set("sisa".to_string()); filter_cell.set(None); }
                                >
                                    "Risiko Sisa"
                                </button>
                            </div>
                            <Show when=move || filter_cell.get().is_some()>
                                <button
                                    type="button"
                                    class="text-[11px] underline text-emerald-200 hover:text-white cursor-pointer"
                                    on:click=move |_| filter_cell.set(None)
                                >
                                    "Reset sel"
                                </button>
                            </Show>
                        </div>

                        <div class="grid grid-cols-[20px_repeat(5,auto)] gap-1 items-center">
                            {(1..=5).rev().map(|p| {
                                view! {
                                    <div class="text-[11px] text-emerald-200 text-center font-semibold">{p}</div>
                                    {(1..=5).map(|s| {
                                        let tr_val = p * s;
                                        let lv_str = calculate_hiradc_level(Some(tr_val));
                                        view! {
                                            {move || {
                                                let mode = matrix_mode.get();
                                                let count = items.get().iter().filter(|r| {
                                                    if mode == "awal" {
                                                        r.p == Some(p) && r.s == Some(s)
                                                    } else {
                                                        r.p2 == Some(p) && r.s2 == Some(s)
                                                    }
                                                }).count();
                                                let selected = filter_cell.get() == Some((p, s));
                                                let cls = matrix_cell_class(lv_str, count, selected);
                                                let title = format!("P{} × S{} = {} ({}): {} aktivitas", p, s, tr_val, lv_str, count);
                                                view! {
                                                    <button
                                                        type="button"
                                                        class=cls
                                                        title=title
                                                        on:click=move |_| {
                                                            if filter_cell.get_untracked() == Some((p, s)) {
                                                                filter_cell.set(None);
                                                            } else {
                                                                filter_cell.set(Some((p, s)));
                                                            }
                                                        }
                                                    >
                                                        {count}
                                                    </button>
                                                }
                                            }}
                                        }
                                    }).collect_view()}
                                }
                            }).collect_view()}
                            <div></div>
                            {(1..=5).map(|s| view! {
                                <div class="text-[11px] text-emerald-200 text-center font-semibold pt-0.5">{s}</div>
                            }).collect_view()}
                        </div>
                        <div class="text-[11px] text-emerald-200/80">"P (baris) × S (kolom). Klik sel untuk menyaring."</div>
                    </div>
                </div>
            </div>

            // Toolbar Filters & Actions
            <Card>
                <CardContent class="p-4 space-y-3">
                    <div class="flex flex-col md:flex-row gap-2.5 md:items-center">
                        <div class="relative flex-1 min-w-0">
                            <IconSearch class="w-4 h-4 text-muted-foreground absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
                            <input
                                type="search"
                                placeholder="Cari aktivitas, bahaya, PIC..."
                                class="w-full h-9 pl-9 pr-3 rounded-md border border-input bg-background text-sm focus:outline-none focus:ring-2 focus:ring-ring"
                                prop:value=move || filter_q.get()
                                on:input=move |ev| filter_q.set(event_target_value(&ev))
                            />
                        </div>
                        <select
                            class="h-9 rounded-md border border-input bg-background px-3 text-sm focus:outline-none focus:ring-2 focus:ring-ring"
                            prop:value=move || filter_bag.get()
                            on:change=move |ev| filter_bag.set(event_target_value(&ev))
                        >
                            <option value="">"Semua Sub-bagian"</option>
                            <For
                                each=move || distinct_bags.get()
                                key=|b| b.clone()
                                children=move |b| {
                                    let val = b.clone();
                                    view! { <option value=val>{b}</option> }
                                }
                            />
                        </select>
                        <select
                            class="h-9 rounded-md border border-input bg-background px-3 text-sm focus:outline-none focus:ring-2 focus:ring-ring"
                            prop:value=move || filter_lv.get()
                            on:change=move |ev| filter_lv.set(event_target_value(&ev))
                        >
                            <option value="">"Semua Tingkat"</option>
                            <option value="High">"High"</option>
                            <option value="Medium">"Medium"</option>
                            <option value="Low">"Low"</option>
                            <option value="none">"Belum dinilai"</option>
                            <option value="usul">"Nilai usulan"</option>
                        </select>
                        <div class="flex flex-wrap gap-2">
                            <Button variant=ButtonVariant::Primary size=ButtonSize::Sm on_click=Callback::new(open_create)>
                                <IconPlus class="w-4 h-4" />
                                <span>"Tambah Baris"</span>
                            </Button>
                            <Button variant=ButtonVariant::Outline size=ButtonSize::Sm on_click=on_export_xlsx>
                                <IconDownload class="w-4 h-4" />
                                <span>"Unduh Excel"</span>
                            </Button>
                        </div>
                    </div>

                    // Column Group Toggles
                    <div class="flex flex-wrap items-center gap-2 pt-2 border-t text-xs">
                        <span class="text-muted-foreground font-medium mr-1">"Tampilkan kolom:"</span>
                        <label class="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full border cursor-pointer select-none hover:bg-muted/50">
                            <input type="checkbox" class="accent-emerald-600" prop:checked=move || show_id.get() on:change=move |ev| show_id.set(event_target_checked(&ev)) />
                            <span>"Identifikasi"</span>
                        </label>
                        <label class="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full border cursor-pointer select-none hover:bg-muted/50">
                            <input type="checkbox" class="accent-emerald-600" prop:checked=move || show_ext.get() on:change=move |ev| show_ext.set(event_target_checked(&ev)) />
                            <span>"Detail tambahan"</span>
                        </label>
                        <label class="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full border cursor-pointer select-none hover:bg-muted/50">
                            <input type="checkbox" class="accent-emerald-600" prop:checked=move || show_awal.get() on:change=move |ev| show_awal.set(event_target_checked(&ev)) />
                            <span>"Risiko awal"</span>
                        </label>
                        <label class="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full border cursor-pointer select-none hover:bg-muted/50">
                            <input type="checkbox" class="accent-emerald-600" prop:checked=move || show_ctl.get() on:change=move |ev| show_ctl.set(event_target_checked(&ev)) />
                            <span>"Pengendalian saat ini"</span>
                        </label>
                        <label class="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full border cursor-pointer select-none hover:bg-muted/50">
                            <input type="checkbox" class="accent-emerald-600" prop:checked=move || show_tl.get() on:change=move |ev| show_tl.set(event_target_checked(&ev)) />
                            <span>"Tindak lanjut"</span>
                        </label>
                        <label class="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full border cursor-pointer select-none hover:bg-muted/50">
                            <input type="checkbox" class="accent-emerald-600" prop:checked=move || show_sisa.get() on:change=move |ev| show_sisa.set(event_target_checked(&ev)) />
                            <span>"Risiko sisa"</span>
                        </label>
                    </div>
                </CardContent>
            </Card>

            // Table / Empty State
            <Show
                when=move || !loading.get()
                fallback=|| view! {
                    <Card><CardContent class="p-8 text-center text-sm text-muted-foreground">"Memuat data HIRADC..."</CardContent></Card>
                }
            >
                <Show
                    when=move || !items.get().is_empty()
                    fallback=move || view! {
                        <Card>
                            <CardContent class="p-10 text-center space-y-3">
                                <div class="mx-auto w-12 h-12 rounded-full bg-muted flex items-center justify-center text-muted-foreground">
                                    <IconAlertTriangle class="w-6 h-6" />
                                </div>
                                <div class="space-y-1">
                                    <h3 class="font-semibold text-base text-foreground">
                                        {move || format!("Belum ada data HIRADC untuk {}", fungsi_label.get())}
                                    </h3>
                                    <p class="text-sm text-muted-foreground max-w-md mx-auto">
                                        "Menu dan register HIRADC sudah siap digunakan. Silakan tambahkan baris aktivitas pertama untuk mulai menyusun identifikasi bahaya dan penilaian risiko."
                                    </p>
                                </div>
                                <div class="pt-2">
                                    <Button variant=ButtonVariant::Primary size=ButtonSize::Sm on_click=Callback::new(open_create)>
                                        <IconPlus class="w-4 h-4" />
                                        <span>"Tambah Baris Pertama"</span>
                                    </Button>
                                </div>
                            </CardContent>
                        </Card>
                    }
                >
                    <Card class="overflow-hidden">
                        <div class="px-4 py-2.5 border-b bg-muted/30 flex flex-wrap items-center justify-between gap-2 text-xs text-muted-foreground">
                            <span>"Nilai P dan S dapat diubah langsung pada tabel; TR & Tingkat terhitung otomatis. Sel kuning = nilai usulan yang wajib diverifikasi."</span>
                            <span class="font-medium text-foreground">
                                {move || format!("Menampilkan {} dari {} baris", filtered_items.get().len(), items.get().len())}
                            </span>
                        </div>
                        <div class="overflow-auto max-h-[70vh]">
                            <table class="w-full border-collapse text-xs">
                                <thead class="sticky top-0 z-20 bg-muted/95 backdrop-blur-xs">
                                    // Group Header Row
                                    <tr class="bg-emerald-900 text-white text-center font-semibold">
                                        <Show when=move || show_id.get()>
                                            <th colspan="8" class="px-2 py-1.5 border-r border-emerald-800">"Identifikasi"</th>
                                        </Show>
                                        <Show when=move || show_ext.get()>
                                            <th colspan="7" class="px-2 py-1.5 border-r border-emerald-800">"Detail Tambahan"</th>
                                        </Show>
                                        <Show when=move || show_awal.get()>
                                            <th colspan="4" class="px-2 py-1.5 border-r border-emerald-800">"Risiko Awal"</th>
                                        </Show>
                                        <Show when=move || show_ctl.get()>
                                            <th colspan="5" class="px-2 py-1.5 border-r border-emerald-800">"Pengendalian Saat Ini"</th>
                                        </Show>
                                        <Show when=move || show_tl.get()>
                                            <th colspan="6" class="px-2 py-1.5 border-r border-emerald-800">"Tindak Lanjut"</th>
                                        </Show>
                                        <Show when=move || show_sisa.get()>
                                            <th colspan="5" class="px-2 py-1.5 border-r border-emerald-800">"Risiko Sisa"</th>
                                        </Show>
                                        <th class="px-2 py-1.5">"Aksi"</th>
                                    </tr>
                                    // Column Header Row
                                    <tr class="border-b bg-muted text-foreground font-semibold text-left">
                                        <Show when=move || show_id.get()>
                                            <th class="px-2.5 py-2 border-r whitespace-nowrap">"No"</th>
                                            <th class="px-2.5 py-2 border-r whitespace-nowrap">"Bagian/Tim"</th>
                                            <th class="px-2.5 py-2 border-r min-w-[160px]">"Aktivitas Utama"</th>
                                            <th class="px-2.5 py-2 border-r min-w-[210px] sticky left-0 z-30 bg-muted">"Sub-aktivitas"</th>
                                            <th class="px-2.5 py-2 border-r min-w-[260px]">"Bahaya & Risiko"</th>
                                            <th class="px-2.5 py-2 border-r min-w-[130px]">"Faktor Bahaya"</th>
                                            <th class="px-2.5 py-2 border-r min-w-[160px]">"Kategori K3"</th>
                                            <th class="px-2.5 py-2 border-r whitespace-nowrap">"Status"</th>
                                        </Show>
                                        <Show when=move || show_ext.get()>
                                            <th class="px-2.5 py-2 border-r min-w-[130px]">"Frekuensi"</th>
                                            <th class="px-2.5 py-2 border-r min-w-[240px]">"Sumber Bahaya"</th>
                                            <th class="px-2.5 py-2 border-r min-w-[140px]">"Kategori Lainnya"</th>
                                            <th class="px-2.5 py-2 border-r min-w-[140px]">"Kondisi Darurat"</th>
                                            <th class="px-2.5 py-2 border-r min-w-[220px]">"Peluang K3"</th>
                                            <th class="px-2.5 py-2 border-r min-w-[140px]">"Peluang Lainnya"</th>
                                            <th class="px-2.5 py-2 border-r min-w-[140px]">"Program HSE (TSP)"</th>
                                        </Show>
                                        <Show when=move || show_awal.get()>
                                            <th class="px-2 py-2 border-r text-center whitespace-nowrap">"P"</th>
                                            <th class="px-2 py-2 border-r text-center whitespace-nowrap">"S"</th>
                                            <th class="px-2 py-2 border-r text-center whitespace-nowrap">"TR"</th>
                                            <th class="px-2.5 py-2 border-r whitespace-nowrap">"Tingkat"</th>
                                        </Show>
                                        <Show when=move || show_ctl.get()>
                                            <th class="px-2.5 py-2 border-r min-w-[150px]">"Eliminasi"</th>
                                            <th class="px-2.5 py-2 border-r min-w-[150px]">"Substitusi"</th>
                                            <th class="px-2.5 py-2 border-r min-w-[210px]">"Rekayasa"</th>
                                            <th class="px-2.5 py-2 border-r min-w-[210px]">"Administrasi"</th>
                                            <th class="px-2.5 py-2 border-r min-w-[210px]">"APD"</th>
                                        </Show>
                                        <Show when=move || show_tl.get()>
                                            <th class="px-2.5 py-2 border-r min-w-[200px]">"Referensi Peraturan"</th>
                                            <th class="px-2.5 py-2 border-r min-w-[120px]">"Estimasi Biaya"</th>
                                            <th class="px-2.5 py-2 border-r min-w-[110px]">"Tenggat"</th>
                                            <th class="px-2.5 py-2 border-r min-w-[110px]">"Tanggal Efektif"</th>
                                            <th class="px-2.5 py-2 border-r min-w-[150px]">"PIC"</th>
                                            <th class="px-2.5 py-2 border-r min-w-[200px]">"Tambahan Pengendalian"</th>
                                        </Show>
                                        <Show when=move || show_sisa.get()>
                                            <th class="px-2 py-2 border-r text-center whitespace-nowrap">"P"</th>
                                            <th class="px-2 py-2 border-r text-center whitespace-nowrap">"S"</th>
                                            <th class="px-2 py-2 border-r text-center whitespace-nowrap">"TR"</th>
                                            <th class="px-2.5 py-2 border-r whitespace-nowrap">"Tingkat"</th>
                                            <th class="px-2.5 py-2 border-r min-w-[160px]">"Keterangan Penurunan"</th>
                                        </Show>
                                        <th class="px-2.5 py-2 whitespace-nowrap">"Aksi"</th>
                                    </tr>
                                </thead>
                                <tbody class="divide-y">
                                    <Show
                                        when=move || !filtered_items.get().is_empty()
                                        fallback=|| view! {
                                            <tr>
                                                <td colspan="40" class="p-8 text-center text-muted-foreground">
                                                    "Tidak ada baris yang cocok dengan saringan saat ini."
                                                </td>
                                            </tr>
                                        }
                                    >
                                        <For
                                            each=move || filtered_items.get()
                                            key=|r| r.id
                                            children=move |r| {
                                                let r_sv = StoredValue::new(r.clone());
                                                let r_edit = r.clone();
                                                let r_clone = r.clone();
                                                let id_verify = r.id.to_string();
                                                let id_del = r.id.to_string();
                                                let usulan_bg = if r.usulan { "bg-yellow-100/80 dark:bg-yellow-950/50" } else { "" };
                                                let lv_cls = level_badge_class(&r.lv);
                                                let lv2_cls = level_badge_class(&r.lv2);
                                                let lv_txt = if r.lv.is_empty() { String::new() } else { format!("{} Risk", r.lv) };
                                                let lv2_txt = if r.lv2.is_empty() { String::new() } else { format!("{} Risk", r.lv2) };
                                                let tr_txt = r.tr.map(|v| v.to_string()).unwrap_or_default();
                                                let tr2_txt = r.tr2.map(|v| v.to_string()).unwrap_or_default();

                                                view! {
                                                    <tr class="hover:bg-muted/30 align-top">
                                                        <Show when=move || show_id.get()>
                                                            <td class="px-2.5 py-2 border-r text-center font-medium">{r.item_no.clone()}</td>
                                                            <td class="px-2.5 py-2 border-r whitespace-nowrap">{r.bag.clone()}</td>
                                                            <td class="px-2.5 py-2 border-r whitespace-pre-wrap font-medium">{r.akt.clone()}</td>
                                                            <td class="px-2.5 py-2 border-r whitespace-pre-wrap sticky left-0 z-10 bg-card font-medium">{r.sub.clone()}</td>
                                                            <td class="px-2.5 py-2 border-r whitespace-pre-wrap">{r.bhy.clone()}</td>
                                                            <td class="px-2.5 py-2 border-r whitespace-pre-wrap">{r.fak.clone()}</td>
                                                            <td class="px-2.5 py-2 border-r whitespace-pre-wrap">{r.kk3.clone()}</td>
                                                            <td class="px-2.5 py-2 border-r whitespace-nowrap">
                                                                {if r.usulan {
                                                                    view! { <Badge variant=BadgeVariant::Warning>"Usulan"</Badge> }.into_any()
                                                                } else {
                                                                    view! { <Badge variant=BadgeVariant::Success>"Terverifikasi"</Badge> }.into_any()
                                                                }}
                                                            </td>
                                                        </Show>
                                                        <Show when=move || show_ext.get()>
                                                            <td class="px-2.5 py-2 border-r whitespace-pre-wrap">{r.frek.clone()}</td>
                                                            <td class="px-2.5 py-2 border-r whitespace-pre-wrap">{r.sbr.clone()}</td>
                                                            <td class="px-2.5 py-2 border-r whitespace-pre-wrap">{r.klain.clone()}</td>
                                                            <td class="px-2.5 py-2 border-r whitespace-pre-wrap">{r.dar.clone()}</td>
                                                            <td class="px-2.5 py-2 border-r whitespace-pre-wrap">{r.pk3.clone()}</td>
                                                            <td class="px-2.5 py-2 border-r whitespace-pre-wrap">{r.plain.clone()}</td>
                                                            <td class="px-2.5 py-2 border-r whitespace-pre-wrap">{r.tsp.clone()}</td>
                                                        </Show>
                                                        <Show when=move || show_awal.get()>
                                                            <td class=format!("px-1 py-1.5 border-r text-center {}", usulan_bg)>
                                                                <select
                                                                    class="h-7 w-12 rounded border border-input/60 bg-transparent text-center text-xs cursor-pointer"
                                                                    prop:value=move || r_sv.with_value(|x| x.p.map(|v| v.to_string()).unwrap_or_default())
                                                                    on:change=move |ev| {
                                                                        let v = parse_score_str(&event_target_value(&ev));
                                                                        update_ps_inline(r_sv.get_value(), "p", v);
                                                                    }
                                                                >
                                                                    <option value="">"–"</option>
                                                                    <option value="1">"1"</option>
                                                                    <option value="2">"2"</option>
                                                                    <option value="3">"3"</option>
                                                                    <option value="4">"4"</option>
                                                                    <option value="5">"5"</option>
                                                                </select>
                                                            </td>
                                                            <td class=format!("px-1 py-1.5 border-r text-center {}", usulan_bg)>
                                                                <select
                                                                    class="h-7 w-12 rounded border border-input/60 bg-transparent text-center text-xs cursor-pointer"
                                                                    prop:value=move || r_sv.with_value(|x| x.s.map(|v| v.to_string()).unwrap_or_default())
                                                                    on:change=move |ev| {
                                                                        let v = parse_score_str(&event_target_value(&ev));
                                                                        update_ps_inline(r_sv.get_value(), "s", v);
                                                                    }
                                                                >
                                                                    <option value="">"–"</option>
                                                                    <option value="1">"1"</option>
                                                                    <option value="2">"2"</option>
                                                                    <option value="3">"3"</option>
                                                                    <option value="4">"4"</option>
                                                                    <option value="5">"5"</option>
                                                                </select>
                                                            </td>
                                                            <td class="px-2 py-2 border-r text-center font-extrabold tabular-nums">{tr_txt.clone()}</td>
                                                            <td class=format!("px-2.5 py-2 border-r font-semibold whitespace-nowrap {}", lv_cls)>{lv_txt.clone()}</td>
                                                        </Show>
                                                        <Show when=move || show_ctl.get()>
                                                            <td class="px-2.5 py-2 border-r whitespace-pre-wrap">{r.elim.clone()}</td>
                                                            <td class="px-2.5 py-2 border-r whitespace-pre-wrap">{r.subs.clone()}</td>
                                                            <td class="px-2.5 py-2 border-r whitespace-pre-wrap">{r.rek.clone()}</td>
                                                            <td class="px-2.5 py-2 border-r whitespace-pre-wrap">{r.adm.clone()}</td>
                                                            <td class="px-2.5 py-2 border-r whitespace-pre-wrap">{r.apd.clone()}</td>
                                                        </Show>
                                                        <Show when=move || show_tl.get()>
                                                            <td class="px-2.5 py-2 border-r whitespace-pre-wrap">{r.r#ref.clone()}</td>
                                                            <td class="px-2.5 py-2 border-r whitespace-pre-wrap">{r.biaya.clone()}</td>
                                                            <td class="px-2.5 py-2 border-r whitespace-pre-wrap">{r.due.clone()}</td>
                                                            <td class="px-2.5 py-2 border-r whitespace-pre-wrap">{r.eff.clone()}</td>
                                                            <td class="px-2.5 py-2 border-r whitespace-pre-wrap">{r.pic.clone()}</td>
                                                            <td class="px-2.5 py-2 border-r whitespace-pre-wrap">{r.tamb.clone()}</td>
                                                        </Show>
                                                        <Show when=move || show_sisa.get()>
                                                            <td class="px-1 py-1.5 border-r text-center">
                                                                <select
                                                                    class="h-7 w-12 rounded border border-input/60 bg-transparent text-center text-xs cursor-pointer"
                                                                    prop:value=move || r_sv.with_value(|x| x.p2.map(|v| v.to_string()).unwrap_or_default())
                                                                    on:change=move |ev| {
                                                                        let v = parse_score_str(&event_target_value(&ev));
                                                                        update_ps_inline(r_sv.get_value(), "p2", v);
                                                                    }
                                                                >
                                                                    <option value="">"–"</option>
                                                                    <option value="1">"1"</option>
                                                                    <option value="2">"2"</option>
                                                                    <option value="3">"3"</option>
                                                                    <option value="4">"4"</option>
                                                                    <option value="5">"5"</option>
                                                                </select>
                                                            </td>
                                                            <td class="px-1 py-1.5 border-r text-center">
                                                                <select
                                                                    class="h-7 w-12 rounded border border-input/60 bg-transparent text-center text-xs cursor-pointer"
                                                                    prop:value=move || r_sv.with_value(|x| x.s2.map(|v| v.to_string()).unwrap_or_default())
                                                                    on:change=move |ev| {
                                                                        let v = parse_score_str(&event_target_value(&ev));
                                                                        update_ps_inline(r_sv.get_value(), "s2", v);
                                                                    }
                                                                >
                                                                    <option value="">"–"</option>
                                                                    <option value="1">"1"</option>
                                                                    <option value="2">"2"</option>
                                                                    <option value="3">"3"</option>
                                                                    <option value="4">"4"</option>
                                                                    <option value="5">"5"</option>
                                                                </select>
                                                            </td>
                                                            <td class="px-2 py-2 border-r text-center font-extrabold tabular-nums">{tr2_txt.clone()}</td>
                                                            <td class=format!("px-2.5 py-2 border-r font-semibold whitespace-nowrap {}", lv2_cls)>{lv2_txt.clone()}</td>
                                                            <td class="px-2.5 py-2 border-r whitespace-pre-wrap">{r.ket.clone()}</td>
                                                        </Show>
                                                        <td class="px-2 py-1.5 whitespace-nowrap">
                                                            <div class="flex items-center gap-1">
                                                                {if r.usulan {
                                                                    let id_v = id_verify.clone();
                                                                    view! {
                                                                        <button
                                                                            type="button"
                                                                            title="Verifikasi nilai usulan"
                                                                            class="inline-flex items-center gap-1 px-2 py-1 rounded border border-emerald-600 text-emerald-700 dark:text-emerald-300 hover:bg-emerald-50 dark:hover:bg-emerald-950 text-[11px] font-semibold cursor-pointer"
                                                                            on:click=move |_| verify_item(id_v.clone())
                                                                        >
                                                                            <IconCheckCircle class="w-3 h-3" />
                                                                            <span>"Verifikasi"</span>
                                                                        </button>
                                                                    }.into_any()
                                                                } else {
                                                                    view! { <span></span> }.into_any()
                                                                }}
                                                                <button
                                                                    type="button"
                                                                    title="Edit baris"
                                                                    class="inline-flex items-center justify-center h-7 w-7 rounded border border-input hover:bg-muted cursor-pointer"
                                                                    on:click=move |_| open_edit(r_edit.clone())
                                                                >
                                                                    <IconPencil class="w-3.5 h-3.5" />
                                                                </button>
                                                                <button
                                                                    type="button"
                                                                    title="Salin baris"
                                                                    class="inline-flex items-center px-2 h-7 rounded border border-input hover:bg-muted text-[11px] font-medium cursor-pointer"
                                                                    on:click=move |_| clone_item(r_clone.clone())
                                                                >
                                                                    "Salin"
                                                                </button>
                                                                <button
                                                                    type="button"
                                                                    title="Hapus baris"
                                                                    class="inline-flex items-center justify-center h-7 w-7 rounded border border-input text-destructive hover:bg-destructive/10 cursor-pointer"
                                                                    on:click=move |_| delete_item(id_del.clone())
                                                                >
                                                                    <IconTrash class="w-3.5 h-3.5" />
                                                                </button>
                                                            </div>
                                                        </td>
                                                    </tr>
                                                }
                                            }
                                        />
                                    </Show>
                                </tbody>
                            </table>
                        </div>
                    </Card>
                </Show>
            </Show>

            // Modal Create / Edit HIRADC
            <Dialog
                open=modal_open
                title="Form Data HIRADC"
                max_width="max-w-4xl"
            >
                <div class="text-xs font-medium text-muted-foreground -mt-2 mb-3">
                    {move || {
                        if editing_id.get().is_some() {
                            format!("Edit Baris HIRADC — {}", fungsi_label.get())
                        } else {
                            format!("Tambah Baris HIRADC — {}", fungsi_label.get())
                        }
                    }}
                </div>
                <form on:submit=save_modal class="space-y-4 max-h-[75vh] overflow-y-auto pr-1">
                    <div class="grid grid-cols-1 sm:grid-cols-4 gap-3">
                        <div class="space-y-1">
                            <Label>"No Aktivitas"</Label>
                            <Input value=f_no placeholder="Contoh: 1" />
                        </div>
                        <div class="space-y-1 sm:col-span-2">
                            <Label>"Bagian / Sub-bagian"</Label>
                            <Input value=f_bag placeholder="Contoh: Tata Usaha / Tim IT" />
                        </div>
                        <div class="space-y-1">
                            <Label>"Frekuensi"</Label>
                            <Input value=f_frek placeholder="Rutin - setiap hari" />
                        </div>
                    </div>

                    <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
                        <div class="space-y-1">
                            <Label>"Aktivitas Utama"</Label>
                            <Input value=f_akt placeholder="Nama aktivitas utama" />
                        </div>
                        <div class="space-y-1">
                            <Label>"Sub-aktivitas"</Label>
                            <Input value=f_sub placeholder="Tahapan atau sub-aktivitas" />
                        </div>
                    </div>

                    <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
                        <div class="space-y-1">
                            <Label>"Bahaya & Risiko"</Label>
                            <Textarea value=f_bhy rows=3 placeholder="Deskripsi bahaya dan risiko" />
                        </div>
                        <div class="space-y-1">
                            <Label>"Sumber Bahaya"</Label>
                            <Textarea value=f_sbr rows=3 placeholder="Man, Mesin/Alat, Bahan, Metode, Lingkungan" />
                        </div>
                    </div>

                    <div class="grid grid-cols-1 sm:grid-cols-3 gap-3">
                        <div class="space-y-1">
                            <Label>"Faktor Bahaya"</Label>
                            <Input value=f_fak placeholder="FISIKA, KIMIA, ERGONOMI..." />
                        </div>
                        <div class="space-y-1">
                            <Label>"Kategori K3"</Label>
                            <Input value=f_kk3 placeholder="Keselamatan Kerja (S) / PAK (H)" />
                        </div>
                        <div class="space-y-1">
                            <Label>"Kondisi Darurat"</Label>
                            <Input value=f_dar placeholder="P3K / Medis, Kebakaran..." />
                        </div>
                    </div>

                    <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
                        <div class="space-y-1">
                            <Label>"Peluang K3"</Label>
                            <Textarea value=f_pk3 rows=2 />
                        </div>
                        <div class="space-y-1">
                            <Label>"Peluang Lainnya & Kategori Lainnya"</Label>
                            <div class="grid grid-cols-2 gap-2">
                                <Input value=f_plain placeholder="Peluang lainnya" />
                                <Input value=f_klain placeholder="Kategori lainnya" />
                            </div>
                        </div>
                    </div>

                    // Risiko Awal
                    <div class="p-3 rounded-lg border bg-muted/30 space-y-2">
                        <div class="flex items-center justify-between">
                            <span class="text-xs font-semibold">"Penilaian Risiko Awal (P × S)"</span>
                            <label class="inline-flex items-center gap-1.5 text-xs cursor-pointer">
                                <input type="checkbox" class="accent-amber-500" prop:checked=move || f_usulan.get() on:change=move |ev| f_usulan.set(event_target_checked(&ev)) />
                                <span>"Tandai sebagai Nilai Usulan (perlu verifikasi)"</span>
                            </label>
                        </div>
                        <div class="grid grid-cols-2 sm:grid-cols-4 gap-3 items-center">
                            <div class="space-y-1">
                                <Label>"Kemungkinan (P: 1–5)"</Label>
                                <Input r#type="number" value=f_p placeholder="1-5" />
                            </div>
                            <div class="space-y-1">
                                <Label>"Keparahan (S: 1–5)"</Label>
                                <Input r#type="number" value=f_s placeholder="1-5" />
                            </div>
                            <div class="space-y-1">
                                <Label>"TR Awal"</Label>
                                <div class="h-9 px-3 rounded-md border bg-background flex items-center text-sm font-bold">
                                    {move || calculate_hiradc_tr(parse_score_str(&f_p.get()), parse_score_str(&f_s.get())).map(|v| v.to_string()).unwrap_or_else(|| "–".to_string())}
                                </div>
                            </div>
                            <div class="space-y-1">
                                <Label>"Tingkat Awal"</Label>
                                <div class="h-9 px-3 rounded-md border bg-background flex items-center text-sm font-semibold">
                                    {move || {
                                        let tr = calculate_hiradc_tr(parse_score_str(&f_p.get()), parse_score_str(&f_s.get()));
                                        let lv = calculate_hiradc_level(tr);
                                        if lv.is_empty() { "–".to_string() } else { format!("{} Risk", lv) }
                                    }}
                                </div>
                            </div>
                        </div>
                    </div>

                    // Pengendalian saat ini
                    <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
                        <div class="space-y-1">
                            <Label>"Eliminasi"</Label>
                            <Textarea value=f_elim rows=2 />
                        </div>
                        <div class="space-y-1">
                            <Label>"Substitusi"</Label>
                            <Textarea value=f_subs rows=2 />
                        </div>
                        <div class="space-y-1">
                            <Label>"Rekayasa Teknik"</Label>
                            <Textarea value=f_rek rows=2 />
                        </div>
                        <div class="space-y-1">
                            <Label>"Administrasi"</Label>
                            <Textarea value=f_adm rows=2 />
                        </div>
                    </div>

                    <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
                        <div class="space-y-1">
                            <Label>"APD"</Label>
                            <Textarea value=f_apd rows=2 />
                        </div>
                        <div class="space-y-1">
                            <Label>"Referensi Peraturan"</Label>
                            <Textarea value=f_ref rows=2 />
                        </div>
                    </div>

                    // Tindak lanjut & Risiko Sisa
                    <div class="grid grid-cols-1 sm:grid-cols-4 gap-3">
                        <div class="space-y-1">
                            <Label>"PIC"</Label>
                            <Input value=f_pic />
                        </div>
                        <div class="space-y-1">
                            <Label>"Estimasi Biaya"</Label>
                            <Input value=f_biaya />
                        </div>
                        <div class="space-y-1">
                            <Label>"Tenggat"</Label>
                            <Input value=f_due />
                        </div>
                        <div class="space-y-1">
                            <Label>"Tanggal Efektif"</Label>
                            <Input value=f_eff />
                        </div>
                    </div>

                    <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
                        <div class="space-y-1">
                            <Label>"Tambahan Pengendalian"</Label>
                            <Input value=f_tamb />
                        </div>
                        <div class="space-y-1">
                            <Label>"Program HSE (TSP)"</Label>
                            <Input value=f_tsp />
                        </div>
                    </div>

                    <div class="p-3 rounded-lg border bg-muted/30 space-y-2">
                        <span class="text-xs font-semibold">"Risiko Sisa (Setelah Pengendalian)"</span>
                        <div class="grid grid-cols-2 sm:grid-cols-4 gap-3 items-center">
                            <div class="space-y-1">
                                <Label>"P Sisa (1–5)"</Label>
                                <Input r#type="number" value=f_p2 placeholder="1-5" />
                            </div>
                            <div class="space-y-1">
                                <Label>"S Sisa (1–5)"</Label>
                                <Input r#type="number" value=f_s2 placeholder="1-5" />
                            </div>
                            <div class="space-y-1 sm:col-span-2">
                                <Label>"Keterangan Penurunan"</Label>
                                <Input value=f_ket placeholder="Catatan penurunan risiko" />
                            </div>
                        </div>
                    </div>

                    <div class="flex justify-end gap-2 pt-2 border-t">
                        <Button variant=ButtonVariant::Outline on_click=Callback::new(move |_| modal_open.set(false))>
                            "Batal"
                        </Button>
                        <Button r#type="submit" disabled=Signal::derive(move || saving.get())>
                            {move || if saving.get() { "Menyimpan..." } else { "Simpan Data" }}
                        </Button>
                    </div>
                </form>
            </Dialog>
        </div>
    }
}
