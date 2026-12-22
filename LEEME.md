# 7 Oriente POS

Caja y control de mesas de un salón de pool. Un solo .exe portable para Windows: guarda sus datos cifrados en la carpeta `datos`, a su lado, y se actualiza solo con versiones firmadas.

- `app/`: el programa en Rust. `interfaz.html` es la pantalla; `src/permisos.rs` decide quién puede hacer qué.
- `referencia/`: la lógica original en JavaScript y su port a Rust, comparados con [rust-anything](https://github.com/erkamyaman/rust-anything).
- `publicar.mjs`: prueba, compila, firma y publica.

La interfaz se rediseñó con unslop, de Damir Sokolovsky (@heydamir), CC BY 4.0.
