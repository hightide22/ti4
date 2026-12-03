"""Small, keyboard-free setup screen for selecting a starter galaxy and factions."""
from __future__ import annotations

import arcade

from board import RESOURCES
import neural_ai


FACTIONS = (
    ('arborec', 'The Arborec', 'mitosis'),
    ('ghost', 'The Ghosts of Creuss', 'slipstream'),
    ('sol', 'Federation of Sol', 'orbital_drop'),
    ('jolnar', 'Universities of Jol-Nar', 'fragile'),
    ('letnev', 'Barony of Letnev', 'armada'),
    ('hacan', 'Emirates of Hacan', 'guild_ships'),
    ('l1z1x', 'The L1Z1X Mindnet', 'assimilate'),
    ('muaat', 'The Embers of Muaat', 'star_forge'),
    ('saar', 'The Clan of Saar', 'scavenge'),
    ('mentak', 'The Mentak Coalition', 'ambush'),
    ('naalu', 'The Naalu Collective', 'foresight'),
    ('nekro', 'The Nekro Virus', 'technological_singularity'),
    ('sardakk', 'Sardakk Norr', 'unrelenting'),
    ('winnu', 'The Winnu', 'reclamation'),
    ('xxcha', 'The Xxcha Kingdom', 'peace_accords'),
    ('yin', 'The Yin Brotherhood', 'indoctrination'),
    ('yssaril', 'The Yssaril Tribes', 'scheming'),
    ('argent', 'The Argent Flight', 'zeal'),
    ('cabal', "The Vuil'raith Cabal", 'devour'),
    ('empyrean', 'The Empyrean', 'voidborn'),
    ('mahact', 'The Mahact Gene-Sorcerers', 'edict'),
    ('naaz', 'The Naaz-Rokha Alliance', 'distant_suns'),
    ('nomad', 'The Nomad', 'the_company'),
    ('titans', 'The Titans of Ul', 'terragenesis'),
    ('keleresm', 'The Council Keleres · Mentak', 'the_tribuni'),
    ('keleresx', 'The Council Keleres · Xxcha', 'the_tribuni'),
    ('keleresa', 'The Council Keleres · Argent', 'the_tribuni'),
)
FACTION_NAMES = {alias: name for alias, name, _ in FACTIONS}
FACTION_ICONS = {alias: f'factions/{alias}.png' for alias, _, _ in FACTIONS}
MAPS = {
    3: ('Official Starter Galaxy', 'Three-player map · 28 systems'),
    4: ('Four-Player Galaxy', 'Four-player map · 37 systems'),
    6: ('Mecatol Conquest', 'Five rings · 5 AI rivals · First to 10 VP'),
}
PANEL = (14, 23, 38)
CARD = (19, 33, 50)
INK = (223, 232, 244)
MUTED = (130, 151, 177)
ACCENT = (100, 207, 224)
GOLD = (245, 194, 103)


class MainMenu:
    def __init__(self):
        self.factions = ['sol', 'jolnar', 'letnev', 'hacan', 'arborec', 'ghost']
        self._player_count = 4
        self.vs_ai = True
        self.human_slot = 3
        self.hits = []
        self.textures = {}
        self.neural_ai_enabled = self.can_toggle_neural_ai

    @property
    def active_factions(self):
        return tuple(self.factions[:self.player_count])

    @property
    def player_count(self):
        return self._player_count

    @player_count.setter
    def player_count(self, count):
        self._player_count = count
        self.human_slot = min(self.human_slot, count - 1)
        if count == 6:
            self.vs_ai = True
        if count not in (3, 4):
            self.neural_ai_enabled = False
        self._ensure_active_factions_are_unique()

    @property
    def neural_policy_supported(self):
        trainable = set(neural_ai.TRAINABLE_FACTIONS)
        if self.player_count == 3:
            return set(self.active_factions) == trainable
        if self.player_count == 4 and self.vs_ai:
            bot_factions = set(self.active_factions)
            bot_factions.discard(self.active_factions[self.human_slot])
            return bot_factions == trainable
        return False

    @property
    def can_toggle_neural_ai(self):
        return self.neural_policy_supported and neural_ai.policy_ready()

    def _ensure_active_factions_are_unique(self):
        aliases = [alias for alias, _, _ in FACTIONS]
        selected = set()
        for slot in range(self._player_count):
            if self.factions[slot] in selected or not self._valid_choice(selected, self.factions[slot]):
                self.factions[slot] = next(alias for alias in aliases
                                           if self._valid_choice(selected, alias))
            selected.add(self.factions[slot])

    @staticmethod
    def _valid_choice(selected, candidate):
        from factions import validate_faction_selection
        if candidate in selected:
            return False
        try:
            validate_faction_selection((*selected, candidate))
        except ValueError:
            return False
        return True

    def select_faction(self, slot, direction):
        if slot < 0 or slot >= self.player_count:
            return
        aliases = [alias for alias, _, _ in FACTIONS]
        index = aliases.index(self.factions[slot])
        selected_elsewhere = {self.factions[other] for other in range(self.player_count)
                              if other != slot}
        for step in range(1, len(aliases) + 1):
            choice = aliases[(index + direction * step) % len(aliases)]
            if self._valid_choice(selected_elsewhere, choice):
                self.factions[slot] = choice
                if not self.neural_policy_supported:
                    self.neural_ai_enabled = False
                return

    def hit_test(self, x, y):
        return next((action for action, left, right, bottom, top in reversed(self.hits)
                     if left <= x <= right and bottom <= y <= top), None)

    def _hit(self, action, left, bottom, width, height):
        self.hits.append((action, left, left + width, bottom, bottom + height))

    def _image(self, relative_path, x, y, size):
        path = RESOURCES / relative_path
        texture = self.textures.get(path)
        if texture is None:
            texture = arcade.load_texture(path)
            self.textures[path] = texture
        rect = arcade.XYWH(x, y, size * texture.width / max(texture.width, texture.height),
                           size * texture.height / max(texture.width, texture.height))
        arcade.draw_texture_rect(texture, rect)

    def draw(self, window):
        self.hits.clear()
        width = min(920, window.width - 36)
        height = min(800 if self.player_count == 6 else 680, window.height - 36)
        left, bottom = (window.width - width) / 2, (window.height - height) / 2
        top = bottom + height
        arcade.draw_lrbt_rectangle_filled(0, window.width, 0, window.height, (5, 10, 18))
        arcade.draw_lrbt_rectangle_filled(left, left + width, bottom, top, PANEL)
        arcade.draw_lrbt_rectangle_outline(left, left + width, bottom, top, (67, 133, 154), 2)
        window.text('menu_title', 'TWILIGHT IMPERIUM IV', left + 30, top - 47, 24, ACCENT)
        window.text('menu_subtitle', 'NEW GALAXY · CHOOSE A MAP AND FACTIONS',
                    left + 32, top - 75, 10, MUTED)

        map_top = top - 110
        map_gap = 14
        map_width = (width - 60 - map_gap * 2) / 3
        map_height = 100
        for index, count in enumerate((3, 4, 6)):
            x = left + 30 + index * (map_width + map_gap)
            y = map_top - map_height
            selected = self.player_count == count
            color = (27, 58, 73) if selected else CARD
            border = ACCENT if selected else (51, 76, 99)
            arcade.draw_lrbt_rectangle_filled(x, x + map_width, y, map_top, color)
            arcade.draw_lrbt_rectangle_outline(x, x + map_width, y, map_top, border, 2 if selected else 1)
            name, subtitle = MAPS[count]
            window.text(('menu_map_name', count), name.upper(), x + 16, map_top - 30,
                        13, ACCENT if selected else INK)
            window.text(('menu_map_subtitle', count), subtitle, x + 16, map_top - 54,
                        10, MUTED)
            window.text(('menu_map_select', count), 'SELECTED' if selected else 'SELECT',
                        x + 16, y + 13, 9, ACCENT if selected else GOLD)
            self._hit(('map', count), x, y, map_width, map_height)

        section_y = map_top - map_height - 32
        window.text('menu_factions_title', 'FACTIONS · EACH FACTION CAN BE USED ONCE',
                    left + 32, section_y, 10, MUTED)
        row_count = 6 if self.player_count == 6 else 4
        compact_rows = self.player_count == 6
        row_height, row_gap = (43, 5) if compact_rows else (57, 7)
        row_top = section_y - 13
        row_width = width - 60
        for slot in range(row_count):
            top_y = row_top - slot * (row_height + row_gap)
            row_bottom = top_y - row_height
            active = slot < self.player_count
            human = active and self.vs_ai and slot == self.human_slot
            background = (27, 58, 73) if human else CARD if active else (15, 23, 35)
            outline = ACCENT if human else (51, 76, 99) if active else (35, 45, 59)
            arcade.draw_lrbt_rectangle_filled(left + 30, left + 30 + row_width,
                                               row_bottom, top_y, background)
            arcade.draw_lrbt_rectangle_outline(left + 30, left + 30 + row_width,
                                                row_bottom, top_y, outline, 1)
            if active:
                alias = self.factions[slot]
                self._image(FACTION_ICONS[alias], left + 56, row_bottom + row_height / 2,
                            30 if compact_rows else 36)
                role = ('YOU' if slot == self.human_slot else 'AI') if self.vs_ai else f'PLAYER {slot + 1}'
                name_x = left + 80 if compact_rows else left + 93
                window.text(('menu_player_slot', slot), role, name_x,
                            top_y - 14, 7 if compact_rows else 8,
                            ACCENT if self.vs_ai and slot == self.human_slot else MUTED)
                window.text(('menu_faction_name', slot), FACTION_NAMES[alias], name_x,
                            row_bottom + (7 if compact_rows else 14),
                            10 if compact_rows else 12, INK)
                button_size = 25 if compact_rows else 32
                button_gap = 5 if compact_rows else 6
                bx = left + 30 + row_width - button_size * 2 - button_gap - 8
                for direction, label, x in ((-1, '‹', bx),
                                            (1, '›', bx + button_size + button_gap)):
                    button_bottom = row_bottom + (9 if compact_rows else 11)
                    arcade.draw_lrbt_rectangle_filled(x, x + button_size,
                                                       button_bottom, button_bottom + button_size,
                                                       (29, 52, 70))
                    arcade.draw_lrbt_rectangle_outline(x, x + button_size,
                                                        button_bottom, button_bottom + button_size,
                                                        (70, 115, 140), 1)
                    window.text(('menu_faction_cycle', slot, direction), label,
                                x + button_size * .34, button_bottom + button_size * .2,
                                14 if compact_rows else 16, ACCENT)
                    self._hit(('faction', slot, direction), x, button_bottom,
                              button_size, button_size)
                self._hit(('human_slot', slot), left + 30, row_bottom, row_width - 90, row_height)
            else:
                window.text(('menu_player_slot', slot), f'PLAYER {slot + 1}', left + 48,
                            top_y - 21, 8, (93, 106, 124))
                window.text(('menu_faction_name', slot), 'Not in this game', left + 48,
                            row_bottom + 14, 11, (93, 106, 124))

        ai_bottom = row_top - row_count * (row_height + row_gap) - 28
        box_left = left + 32
        if compact_rows:
            window.text('menu_ai_label', 'ONE HUMAN · FIVE AI · RIVAL FACTIONS SHUFFLED EACH GAME',
                        box_left, ai_bottom + 6, 9, ACCENT)
        else:
            arcade.draw_lrbt_rectangle_filled(box_left, box_left + 22, ai_bottom, ai_bottom + 22,
                                               (31, 78, 83) if self.vs_ai else CARD)
            arcade.draw_lrbt_rectangle_outline(box_left, box_left + 22, ai_bottom, ai_bottom + 22,
                                                ACCENT, 2)
            if self.vs_ai:
                window.text('menu_ai_check', '✓', box_left + 4, ai_bottom + 3, 14, ACCENT)
            window.text('menu_ai_label', 'PLAY AGAINST AI · CLICK YOUR FACTION ABOVE',
                        box_left + 34, ai_bottom + 6, 11, INK if self.vs_ai else MUTED)
            self._hit(('toggle_ai',), box_left, ai_bottom, width - 64, 24)
            if self.player_count in (3, 4):
                neural_bottom = ai_bottom - 30
                neural_available = self.can_toggle_neural_ai
                arcade.draw_lrbt_rectangle_filled(
                    box_left, box_left + 22, neural_bottom, neural_bottom + 22,
                    (31, 78, 83) if self.neural_ai_enabled else CARD)
                arcade.draw_lrbt_rectangle_outline(
                    box_left, box_left + 22, neural_bottom, neural_bottom + 22,
                    ACCENT if neural_available else (72, 83, 97), 2 if self.neural_ai_enabled else 1)
                if self.neural_ai_enabled:
                    window.text('menu_neural_check', '✓', box_left + 4,
                                neural_bottom + 3, 14, ACCENT)
                if neural_available:
                    label = 'EXPERIMENTAL NEURAL POLICY · BOT TURNS ONLY'
                    color = INK if self.neural_ai_enabled else MUTED
                    self._hit(('toggle_neural_ai',), box_left, neural_bottom,
                              width - 64, 24)
                elif not neural_ai.policy_ready():
                    label, color = 'NEURAL POLICY · TRAINING CHECKPOINT REQUIRED', MUTED
                elif self.player_count == 3:
                    label, color = 'NEURAL POLICY SUPPORTS SOL / JOL-NAR / LETNEV', MUTED
                elif not self.vs_ai:
                    label, color = 'ENABLE PLAY AGAINST AI FIRST', MUTED
                else:
                    label, color = 'NEURAL POLICY NEEDS SOL / JOL-NAR / LETNEV AS THE THREE AI RIVALS', MUTED
                window.text('menu_neural_ai_label', label, box_left + 34,
                            neural_bottom + 6, 9, color)

        start_bottom = bottom + 24
        start_width, start_height = 224, 42
        start_left = left + (width - start_width) / 2
        arcade.draw_lrbt_rectangle_filled(start_left, start_left + start_width,
                                           start_bottom, start_bottom + start_height, (31, 78, 83))
        arcade.draw_lrbt_rectangle_outline(start_left, start_left + start_width,
                                            start_bottom, start_bottom + start_height, ACCENT, 1)
        window.text('menu_start', 'START GAME', start_left + 58, start_bottom + 14, 12, INK)
        self._hit(('start',), start_left, start_bottom, start_width, start_height)
