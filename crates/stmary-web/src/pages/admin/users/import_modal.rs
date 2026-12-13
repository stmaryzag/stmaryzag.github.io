//! The paste/CSV import MODAL (split from `import_csv.rs` for the
//! ≤400-line budget): parse preview table, auto-parents toggle, per-row
//! import loop with live log + progress, and the credentials copy/CSV
//! download. The parsing + write loop live in `import_csv.rs`.

use leptos::prelude::*;

use crate::store::toasts::Toasts;
use crate::ui::icon::{Icon, IconName};

use super::super::{copy_value, download_text_file, today_str};
use super::import_csv::{
    import_credentials_csv, import_credentials_text, parse_paste_rows, run_import, ImportRow,
};
use super::state::UsersState;

/// The paste-import modal.
#[component]
pub(crate) fn ImportModal(
    open: RwSignal<bool>,
    state: UsersState,
    toasts: Toasts,
) -> impl IntoView {
    let paste: RwSignal<String> = RwSignal::new(String::new());
    let rows: RwSignal<Vec<ImportRow>> = RwSignal::new(Vec::new());
    let auto_parents: RwSignal<bool> = RwSignal::new(true);
    let importing: RwSignal<bool> = RwSignal::new(false);
    let finished: RwSignal<bool> = RwSignal::new(false);
    let progress: RwSignal<(usize, usize)> = RwSignal::new((0, 0));
    let logs: RwSignal<Vec<String>> = RwSignal::new(Vec::new());
    let copied: RwSignal<bool> = RwSignal::new(false);

    let parse = move |_: leptos::ev::MouseEvent| {
        let parsed = parse_paste_rows(&paste.get_untracked());
        if parsed.is_empty() {
            toasts.error("لم يتم العثور على أي صفوف صالحة في البيانات الملصقة.");
            return;
        }
        rows.set(parsed);
        finished.set(false);
    };

    let run = move |_: leptos::ev::MouseEvent| {
        let list = rows.get_untracked();
        if list.is_empty() {
            return;
        }
        importing.set(true);
        progress.set((0, list.len()));
        leptos::task::spawn_local(async move {
            // Live loop: per-row writes, log + progress per row.
            let mut all_logs: Vec<String> = Vec::new();
            for row in &list {
                let mut single = run_import(
                    &state,
                    std::slice::from_ref(row),
                    auto_parents.get_untracked(),
                )
                .await;
                all_logs.append(&mut single);
                logs.set(all_logs.clone());
                progress.update(|(c, t)| {
                    *c += 1;
                    *t = list.len();
                });
            }
            importing.set(false);
            finished.set(true);
            toasts.success(format!(
                "تم الانتهاء من معالجة {} صف من البيانات",
                list.len()
            ));
        });
    };

    let copy_creds = move |_: leptos::ev::MouseEvent| {
        let text = import_credentials_text(&rows.get_untracked());
        leptos::task::spawn_local(async move {
            if copy_value(&text, "بيانات الدخول", toasts).await {
                copied.set(true);
                let clear = copied;
                gloo_timers::callback::Timeout::new(3000, move || clear.set(false)).forget();
            }
        });
    };
    let download_creds = move |_: leptos::ev::MouseEvent| {
        let today = today_str();
        let filename = format!("بيانات_دخول_الشمامسة_{today}.csv");
        let csv = import_credentials_csv(&rows.get_untracked());
        match download_text_file(&filename, "text/csv;charset=utf-8;", &csv) {
            Ok(()) => toasts.success("تم تنزيل ملف بيانات الدخول."),
            Err(_) => toasts.error("تعذّر تنزيل ملف البيانات."),
        }
    };
    let close = move |_: leptos::ev::MouseEvent| {
        open.set(false);
        rows.set(Vec::new());
        paste.set(String::new());
        finished.set(false);
        logs.set(Vec::new());
    };

    view! {
        <crate::ui::modal::Modal open=open title="استيراد وإنشاء حسابات الشمامسة (CSV / لصق)".to_string()>
            <div class="imp-body">
                <p class="adm-note">
                    "الصق صفوف الشمامسة من Excel مباشرة (أو محتوى ملف CSV): يتعرف النظام تلقائياً على أعمدة الاسم/رقم الهاتف/الصف/الميلاد… "
                    "أو بدون رأس أعمدة بالترتيب: الاسم، الصف، الهاتف. تُولَّد أسماء الدخول وكلمات المرور تلقائياً."
                </p>
                <textarea class="input imp-paste" rows="6" placeholder="الاسم الكامل    الصف    رقم الهاتف"
                    prop:value=move || paste.get()
                    on:input=move |ev| paste.set(event_target_value(&ev))/>
                <div class="imp-toolbar">
                    <button type="button" class="btn btn-soft" on:click=parse>"تحليل البيانات"</button>
                    {move || {
                        (!rows.get().is_empty() && !finished.get()).then(|| view! {
                            <label class="imp-auto">
                                <input type="checkbox" prop:checked=move || auto_parents.get()
                                    on:change=move |ev| auto_parents.set(event_target_checked(&ev))/>
                                "توليد وربط حسابات أولياء الأمور تلقائياً لكل الشمامسة أثناء الاستيراد"
                            </label>
                        })
                    }}
                </div>
                {move || {
                    let list = rows.get();
                    (!list.is_empty() && !finished.get()).then(move || {
                        let n = list.len();
                        view! {
                            <p class="imp-count">
                                "تم استخراج "
                                <b>{n}</b>
                                " شماس جاهز للإنشاء — أسماء دخول وكلمات مرور عشوائية:"
                            </p>
                            <div class="table-wrap imp-preview">
                                <table class="table">
                                    <thead>
                                        <tr>
                                            <th>"#"</th><th>"الاسم"</th><th>"اسم الدخول"</th>
                                            <th>"كلمة السر"</th><th>"الهاتف"</th><th>"الصف"</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {list
                                            .into_iter()
                                            .enumerate()
                                            .map(|(i, r)| {
                                                view! {
                                                    <tr class="table-row">
                                                        <td class="adm-muted">{i + 1}</td>
                                                        <td class="gen-name">{r.full_name}</td>
                                                        <td class="ltr-token" dir="ltr">{r.username}</td>
                                                        <td class="ltr-token gen-pwd" dir="ltr">{r.password}</td>
                                                        <td class="ltr-token" dir="ltr">
                                                            {if r.own_phone.is_empty() { r.dad_phone.clone() } else { r.own_phone.clone() }}
                                                        </td>
                                                        <td class="adm-muted">{if r.grade.is_empty() { "-".into() } else { r.grade.clone() }}</td>
                                                    </tr>
                                                }
                                            })
                                            .collect_view()}
                                    </tbody>
                                </table>
                            </div>
                        }
                    })
                }}
                {move || {
                    (importing.get() || progress.get().0 > 0).then(move || {
                        let (cur, total) = progress.get();
                        view! {
                            <div class="imp-progress">
                                <span>{if importing.get() { "جاري إنشاء الحسابات…" } else { "اكتمل الإنشاء" } }</span>
                                <span class="ltr-token" dir="ltr">{format!("{cur} / {total}")}</span>
                                <span class="bar-track"><span class="bar-fill" style=bar_style(cur, total)/></span>
                            </div>
                        }
                    })
                }}
                {move || {
                    (!logs.get().is_empty()).then(move || {
                        let lines = logs.get();
                        view! {
                            <div class="imp-log">
                                {lines
                                    .into_iter()
                                    .map(|l| view! { <p class="imp-log-line">{l}</p> })
                                    .collect_view()}
                            </div>
                        }
                    })
                }}
                {move || {
                    finished.get().then(|| view! {
                        <div class="imp-done">
                            <span class="imp-done-icon"><Icon name=IconName::Shield size=22/></span>
                            <p>"تم إنشاء وتفعيل الحسابات بنجاح! نسّب أو نزّل بيانات الدخول لتسليمها للشمامسة."</p>
                            <span class="imp-done-actions">
                                <button type="button" class="btn btn-primary" on:click=copy_creds>
                                    {move || if copied.get() { "تم النسخ للحافظة!" } else { "نسخ قائمة الحسابات وكلمات المرور" }}
                                </button>
                                <button type="button" class="btn btn-soft" on:click=download_creds>
                                    <Icon name=IconName::Download size=14/>
                                    "تنزيل ملف بيانات الدخول (CSV)"
                                </button>
                            </span>
                        </div>
                    })
                }}
                <div class="confirm-actions">
                    <button type="button" class="btn btn-ghost" on:click=close>
                        {move || if finished.get() { "إغلاق" } else { "إلغاء" }}
                    </button>
                    {move || {
                        (!rows.get().is_empty() && !finished.get() && !importing.get())
                            .then(move || view! {
                                <button type="button" class="btn btn-primary" on:click=run>
                                    {format!("بدء إنشاء وتفعيل الـ {} حساب", rows.get().len())}
                                </button>
                            })
                    }}
                </div>
            </div>
        </crate::ui::modal::Modal>
    }
}

/// Progress-bar inline width (clamped 0..100%).
fn bar_style(cur: usize, total: usize) -> String {
    let pct = ((cur * 100) / total.max(1)).min(100);
    format!("inline-size: {pct}%")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bar_style_clamps() {
        assert_eq!(bar_style(0, 4), "inline-size: 0%");
        assert_eq!(bar_style(1, 4), "inline-size: 25%");
        assert_eq!(bar_style(9, 4), "inline-size: 100%");
        assert_eq!(bar_style(0, 0), "inline-size: 0%");
    }
}
