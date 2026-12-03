// Neue oder geänderte Migrationen lösen einen Neubau aus (sqlx::migrate! bettet sie beim Bauen ein).
fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
