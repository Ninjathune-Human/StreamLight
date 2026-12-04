// Sous Windows, pas de console derrière la fenêtre en version de production.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    obs_leger_lib::run()
}
