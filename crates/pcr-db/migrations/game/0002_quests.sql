-- Les quêtes du jour et de la semaine (additif : la version d'avant ignore ces tables).

-- Les quêtes tirées, les mêmes pour tous les dresseurs. Tout ce qui fait la quête est figé au tirage
-- (objectif, type demandé, récompense) : un réglage retouché ne change jamais une période en cours.
-- `scope` et `period` : le jour (« 2026-12-22 ») ou le lundi de la semaine, à Paris. La dernière place
-- de chaque période est le bonus (`kind` = 'bonus'). `reward` : [["ball_poke", 2], …].
CREATE TABLE pokemon_quests (
    scope  TEXT    NOT NULL CHECK (scope IN ('day', 'week')),
    period TEXT    NOT NULL,
    slot   INTEGER NOT NULL CHECK (slot >= 0),
    kind   TEXT    NOT NULL,
    target INTEGER NOT NULL CHECK (target > 0),
    param  TEXT,
    reward TEXT    NOT NULL CHECK (json_valid(reward)),
    PRIMARY KEY (scope, period, slot)
) STRICT, WITHOUT ROWID;

-- Les récompenses réclamées : la clé primaire interdit de payer deux fois.
CREATE TABLE pokemon_quest_claims (
    user_id    INTEGER NOT NULL,
    scope      TEXT    NOT NULL,
    period     TEXT    NOT NULL,
    slot       INTEGER NOT NULL,
    claimed_at INTEGER NOT NULL,
    PRIMARY KEY (user_id, scope, period, slot),
    FOREIGN KEY (scope, period, slot) REFERENCES pokemon_quests (scope, period, slot)
) STRICT, WITHOUT ROWID;

-- Journal des captures (salon, pêche, parc safari), écrit à l'entrée en boîte. `is_new` : l'espèce
-- manquait au dresseur à cet instant, ce qu'aucune autre table ne permet de retrouver après coup.
CREATE TABLE pokemon_captures (
    id         INTEGER PRIMARY KEY,
    user_id    INTEGER NOT NULL,
    species_id INTEGER NOT NULL,
    is_shiny   INTEGER NOT NULL CHECK (is_shiny IN (0, 1)),
    is_new     INTEGER NOT NULL CHECK (is_new IN (0, 1)),
    origin     TEXT    NOT NULL CHECK (origin IN ('capture', 'safari')),
    caught_at  INTEGER NOT NULL
) STRICT;
CREATE INDEX pokemon_captures_user ON pokemon_captures (user_id, caught_at);

-- La progression se lit dans les journaux du dresseur, bornés à la période.
CREATE INDEX pokemon_throws_user_time ON pokemon_throws (user_id, thrown_at);
CREATE INDEX pokemon_spawns_reserved ON pokemon_spawns (reserved_for, spawned_at)
    WHERE reserved_for IS NOT NULL;
CREATE INDEX pokemon_evolutions_user ON pokemon_evolutions (user_id, created_at);
CREATE INDEX pokemon_eggs_user ON pokemon_eggs (user_id, laid_at);
CREATE INDEX pokemon_lottery_draws_user ON pokemon_lottery_draws (user_id, drawn_at);
