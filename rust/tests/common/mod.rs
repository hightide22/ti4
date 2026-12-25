use ti4_core::game::Game;

pub fn finish_starting_secrets(game: &mut Game) {
    while let Some((seat, cards)) = game.starting_secret_choice() {
        let alias = cards[0].alias.clone();
        game.choose_starting_secret(seat, &alias).unwrap();
    }
}
