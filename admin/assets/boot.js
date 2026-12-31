// Starts the admin. This is a file of its own (not inline in index.html) so that the
// Content-Security-Policy of the admin can forbid inline scripts.
import init from "/admin/headla_admin.js";
init({ module_or_path: "/admin/headla_admin_bg.wasm" });
