pub mod adventure_gallery;
pub mod character_gallery;
mod helper;

pub(crate) use helper::slug;

/// Every gallery writes under this folder, so a shot and the lore banner of the
/// same adventure sit together.
pub(crate) const ADVENTURES_DIR: &str = "adventures";
pub(crate) const CHARACTERS_DIR: &str = "characters";
