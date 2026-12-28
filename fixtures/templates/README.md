# Frozen copies of the templates

The tests that need a template's recipe and defaults (`crates/core/src/*_tests.rs`, the editors'
node tests) read these copies, not `web/templates/`. The app can change a template's defaults,
add templates and take them out (docs/templates.md) without a code change, and that must never
break a test. `templates_tests.rs` still opens and prints every template that ships; its stricter
checks of our own recipes run on these copies, so a new recipe of ours belongs here too.

Changing a template's recipe on purpose (a new setting, a fix the tests should cover)? Copy the
new version here too and update its tests in the same change.
