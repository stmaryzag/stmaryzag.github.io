//! Skeleton — shimmer loading placeholder (plan §8.2; every list/table
//! first-load state; used pervasively from stage C).

use leptos::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum SkeletonKind {
    #[default]
    Lines,
    Card,
    Row,
}

#[component]
pub fn Skeleton(#[prop(default = SkeletonKind::Lines)] kind: SkeletonKind) -> impl IntoView {
    match kind {
        SkeletonKind::Lines => view! {
            <div class="skeleton skeleton-lines">
                <span class="skeleton-line w-60"/>
                <span class="skeleton-line w-90"/>
                <span class="skeleton-line w-40"/>
            </div>
        }
        .into_any(),
        SkeletonKind::Card => view! {
            <div class="skeleton skeleton-card">
                <span class="skeleton-title"/>
                <span class="skeleton-line w-90"/>
                <span class="skeleton-line w-70"/>
            </div>
        }
        .into_any(),
        SkeletonKind::Row => view! {
            <div class="skeleton skeleton-row">
                <span class="skeleton-avatar"/>
                <span class="skeleton-col">
                    <span class="skeleton-line w-60"/>
                    <span class="skeleton-line w-30"/>
                </span>
            </div>
        }
        .into_any(),
    }
}
