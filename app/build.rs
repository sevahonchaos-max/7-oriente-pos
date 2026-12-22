fn main() {
    println!("cargo:rerun-if-env-changed=VERSION_7O");
    println!("cargo:rerun-if-env-changed=REPO_7O");
    println!("cargo:rustc-env=VERSION_7O={}", std::env::var("VERSION_7O").unwrap_or("0".into()));
    println!("cargo:rustc-env=REPO_7O={}", std::env::var("REPO_7O").unwrap_or_default());
    let mut r = winresource::WindowsResource::new();
    r.set_icon("icono.ico").set("ProductName", "7 Oriente POS").set("FileDescription", "7 Oriente POS");
    r.compile().expect("recursos de Windows");
}
