mod alignment;
mod embedded;
mod export;
mod http;
mod inspect;
mod metadata;
mod package;
mod units;

fn model_extension(extension: &str) -> bool {
    matches!(
        extension,
        "wrl" | "vrml" | "x3d" | "step" | "stp" | "stl" | "skp"
    )
}
