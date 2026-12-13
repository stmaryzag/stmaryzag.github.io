//! Avatar — initials on a khorus-gradient disc, or a base64 photo (plan §8.2).
//! The gradient rides the `--khorus` custom property (khorus accent).

use leptos::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum AvatarSize {
    #[default]
    Md,
    Sm,
    Lg,
}

const fn size_class(s: AvatarSize) -> &'static str {
    match s {
        AvatarSize::Md => "avatar-md",
        AvatarSize::Sm => "avatar-sm",
        AvatarSize::Lg => "avatar-lg",
    }
}

/// Initials: first letter of the first two Arabic/Latin words.
pub fn initials_of(name: &str) -> String {
    let mut chars = name
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2);
    let a = chars.next().unwrap_or('؟');
    match chars.next() {
        Some(b) => format!("{a}{b}"),
        None => a.to_string(),
    }
}

#[component]
pub fn Avatar(
    #[prop(into)] name: String,
    #[prop(optional, into)] photo: Option<String>,
    #[prop(optional, into)] color: Option<String>,
    #[prop(default = AvatarSize::Md)] size: AvatarSize,
) -> impl IntoView {
    let style = color.map(|c| format!("--khorus: {c}")).unwrap_or_default();
    let photo = photo.filter(|p| !p.is_empty());
    view! {
        <span class=format!("avatar-kit {}", size_class(size)) style=style>
            {match photo {
                Some(src) => view! {
                    <img class="avatar-photo" src=src alt=format!("صورة {name}")/>
                }
                .into_any(),
                None => view! { <span class="avatar-initials">{initials_of(&name)}</span> }.into_any(),
            }}
        </span>
    }
}
