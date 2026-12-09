//! Command-line interface to the Stund time tracker.

fn main() -> anyhow::Result<()> {
    let path = stund_core::default_db_path()?;
    let db = stund_core::Db::open(&path)?;
    println!("stund {}", env!("CARGO_PKG_VERSION"));
    println!("Database: {}", path.display());
    println!("Schema version: {}", db.schema_version()?);
    Ok(())
}
