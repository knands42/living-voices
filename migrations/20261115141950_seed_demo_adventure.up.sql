-- The alpha adventure, seeded into every fresh database: a three-hander with a
-- full four-act arc (tavern → garden → tree → reward), so the whole flow can be
-- played without authoring anything first.
INSERT OR IGNORE INTO tag (value)
VALUES ('fantasy'),
       ('winter'),
       ('quest'),
       ('alpha'),
       ('protagonist'),
       ('ally'),
       ('bard'),
       ('barbarian'),
       ('mage');

INSERT INTO adventure (id, title, headline, tone, status)
VALUES ('7a1c0f42-9d3e-4b6a-8f21-000000000001',
        'The Cursed Garden',
        'A winter tavern, a road that closes at dusk, and a tree the crown has already promised to pay for.',
        'cold, wry, fairy-tale fantasy',
        'private');

INSERT INTO adventure_tag (adventure_id, tag)
VALUES ('7a1c0f42-9d3e-4b6a-8f21-000000000001', 'fantasy'),
       ('7a1c0f42-9d3e-4b6a-8f21-000000000001', 'winter'),
       ('7a1c0f42-9d3e-4b6a-8f21-000000000001', 'quest'),
       ('7a1c0f42-9d3e-4b6a-8f21-000000000001', 'alpha');

INSERT INTO narrator (id, adventure_id, name, instructions)
VALUES ('7a1c0f42-9d3e-4b6a-8f21-000000000002',
        '7a1c0f42-9d3e-4b6a-8f21-000000000001',
        'Narrator',
        'Narrate cold and dry, with a traveller''s ear for weather and a fairy tale''s sense of debt. Keep sentences short. Let the snow, the tavern door and the orchard wall do the talking, and never explain a thing the three could work out between them.');

INSERT INTO lore (id, adventure_id, text)
VALUES ('7a1c0f42-9d3e-4b6a-8f21-000000000003',
        '7a1c0f42-9d3e-4b6a-8f21-000000000001',
        'The Winter Tavern stands at the last ford before the Frostmere: the only roof between the frozen road and the orchard wall, and the only place to be when the light goes, because the ford takes the ice at dusk and no one crosses after. Behind the wall lies the Cursed Garden, the orchard of a house that burned, and at its heart the cursed tree, which no axe has ever bitten and no winter has ever killed. Nothing carried out of that garden has grown since the tree went black, and the ground around it is bare of snow and of everything else. The crown pays for one thing only: the garden''s return to life, plainly and in coin, once the tree is down and green shows through the frost. The notice says nothing about how a tree like that is killed, and the tavern''s regulars will not say either, until they are asked in the right order.');

INSERT INTO character (id, adventure_id, name, genre, headline, backstory, appearance,
                       appearance_current_body, appearance_current_outfit, appearance_current_pose,
                       relations, message_example, status, is_player)
VALUES ('7a1c0f42-9d3e-4b6a-8f21-000000000011',
        '7a1c0f42-9d3e-4b6a-8f21-000000000001',
        'Alric Fenn',
        'male',
        'A bard with a frost-cracked lute, a good memory and no coin for the road ahead.',
        'Alric sang for coppers in the low towns until a song about the cursed garden earned him a night in a cold cell and a warning to keep moving. He left with the song still in his mouth and the crown''s notice in his coat: the garden pays, for whoever makes it live again.',
        'man in his late twenties, warm brown skin, shoulder-length dark curls gone grey at the temples with frost, a singer''s quick mouth, a notch missing from one ear, painterly fantasy illustration, lantern light on snow',
        NULL,
        'patched wool coat, a red scarf wound twice, gloves with the fingers cut out, the lute case slung behind one shoulder',
        NULL,
        '["Travels with: Hilde Ironbrand and Ovin Sallow"]',
        NULL,
        'present',
        1),
       ('7a1c0f42-9d3e-4b6a-8f21-000000000012',
        '7a1c0f42-9d3e-4b6a-8f21-000000000001',
        'Hilde Ironbrand',
        'female',
        'A north-road fighter who has wintered through worse and does not talk about the winter before that.',
        'Hilde came south with a mercenary band and stayed when the band did not. She has killed for pay twice and disliked it both times; the crown''s bounty on a tree is the first work she has heard of that she might actually enjoy.',
        'tall woman in her thirties, ruddy wind-burned skin, pale blonde braids bound with iron rings, a broken nose, a broad jaw, heavy shoulders under a bearskin, painterly fantasy illustration, blue winter dusk',
        NULL,
        'bearskin cloak over a leather cuirass, an axe at the hip and a round shield across the back, fur-lined boots laced to the knee',
        NULL,
        '["Travels with: Alric Fenn and Ovin Sallow"]',
        'You: "The tavern is another mile down."

Hilde: *does not slow* "Then it is a mile. Say a thing long enough and it starts sounding like an argument against walking."

You: "And if the ford is already closed?"

Hilde: *taps the axe against her boot to break the ice off it* "Then we sleep in the cold and I have opinions about that in the morning."',
        'present',
        0),
       ('7a1c0f42-9d3e-4b6a-8f21-000000000013',
        '7a1c0f42-9d3e-4b6a-8f21-000000000001',
        'Ovin Sallow',
        'male',
        'An old mage who has outlived his tower, his students and his patience, and wants one clean answer before he goes.',
        'Ovin studied the garden''s tree for a season, wrote a paper on it, and was told by his college that the tree did not exist. He has carried the paper ever since, looking for a chance to be proved either wrong or right.',
        'old man, narrow face, thin white beard, one eye milky and one clear, cracked spectacles pushed up into his hair, a heavy coat gone shiny at the cuffs, painterly fantasy illustration, candlelight',
        NULL,
        'long grey coat over three layers of wool, a satchel of chalk and knotted string, a walking staff capped with cold iron',
        NULL,
        '["Travels with: Alric Fenn and Hilde Ironbrand"]',
        'You: "You have been quiet since the ford."

Ovin: *taps the staff down, listening to the ice ring* "I am counting how many things I was wrong about. It is a longer list than the other one, and I would like to finish it before the cold finishes me."

You: "And the tree? Are you wrong about the tree?"

Ovin: *a dry, unhappy laugh* "Ask me on the other side of that wall."',
        'present',
        0);

INSERT INTO character_trait (character_id, position, value)
VALUES ('7a1c0f42-9d3e-4b6a-8f21-000000000011', 0, 'Remembers every song he hears once'),
       ('7a1c0f42-9d3e-4b6a-8f21-000000000011', 1, 'Talks first and pays for it later'),
       ('7a1c0f42-9d3e-4b6a-8f21-000000000012', 0, 'Counts the exits before the faces'),
       ('7a1c0f42-9d3e-4b6a-8f21-000000000012', 1, 'Will not lie, and will not repeat a lie'),
       ('7a1c0f42-9d3e-4b6a-8f21-000000000013', 0, 'Answers a question with a better one'),
       ('7a1c0f42-9d3e-4b6a-8f21-000000000013', 1, 'Trusts nothing he cannot write down');

INSERT INTO character_tag (character_id, tag)
VALUES ('7a1c0f42-9d3e-4b6a-8f21-000000000011', 'protagonist'),
       ('7a1c0f42-9d3e-4b6a-8f21-000000000011', 'bard'),
       ('7a1c0f42-9d3e-4b6a-8f21-000000000012', 'ally'),
       ('7a1c0f42-9d3e-4b6a-8f21-000000000012', 'barbarian'),
       ('7a1c0f42-9d3e-4b6a-8f21-000000000013', 'ally'),
       ('7a1c0f42-9d3e-4b6a-8f21-000000000013', 'mage');

INSERT INTO act (id, adventure_id, ordinal, goal, trigger, status, running_digest,
                 last_closure_score)
VALUES ('7a1c0f42-9d3e-4b6a-8f21-000000000021',
        '7a1c0f42-9d3e-4b6a-8f21-000000000001',
        0,
        'Reach the Winter Tavern before the ford closes at dusk.',
        NULL,
        'unstarted',
        'Alric Fenn, Hilde Ironbrand and Ovin Sallow came up the winter road with the crown''s notice between them: destroy the cursed tree in the garden behind the tavern, and the crown pays. The tavern is one lit window below the last rise and the ford freezes when the light goes. Ovin stopped at the sight of the orchard wall, where the snow does not lie, and said so out loud.',
        3),
       ('7a1c0f42-9d3e-4b6a-8f21-000000000022',
        '7a1c0f42-9d3e-4b6a-8f21-000000000001',
        1,
        'Learn at the tavern how the Cursed Garden can be entered.',
        'The three take a table at the Winter Tavern and the talk turns to the garden.',
        'unstarted',
        NULL,
        0),
       ('7a1c0f42-9d3e-4b6a-8f21-000000000023',
        '7a1c0f42-9d3e-4b6a-8f21-000000000001',
        2,
        'Destroy the cursed tree, and see the garden come back to life.',
        'The way into the garden is known and the three leave the tavern for the orchard.',
        'unstarted',
        NULL,
        0),
       ('7a1c0f42-9d3e-4b6a-8f21-000000000024',
        '7a1c0f42-9d3e-4b6a-8f21-000000000001',
        3,
        'Bring word to the kingdom and take the reward the crown promised.',
        'The cursed tree is down and green shows through the frost.',
        'unstarted',
        NULL,
        0);

INSERT INTO fact (id, adventure_id, facts)
VALUES ('7a1c0f42-9d3e-4b6a-8f21-000000000031',
        '7a1c0f42-9d3e-4b6a-8f21-000000000001',
        '[{"subject": "the Winter Tavern", "fact": "The only roof between the frozen road and the orchard wall, and the only place to be when the ford closes."},
          {"subject": "the ford", "fact": "Takes the ice at dusk, and no one crosses it after."},
          {"subject": "the Cursed Garden", "fact": "The orchard behind the tavern wall; nothing carried out of it has grown since the tree went black."},
          {"subject": "the cursed tree", "fact": "No axe has bitten it and no winter has killed it. The crown pays only once it is down and the garden lives."},
          {"subject": "Ovin Sallow", "fact": "Wrote a paper on the tree that his college refused to accept, and means to be proved right or wrong."}]');

INSERT INTO state (id, adventure_id, day, place, characters_present, open_threads,
                   character_conditions)
VALUES ('7a1c0f42-9d3e-4b6a-8f21-000000000032',
        '7a1c0f42-9d3e-4b6a-8f21-000000000001',
        'First evening on the winter road',
        'The last rise above the Winter Tavern',
        '["Hilde Ironbrand", "Ovin Sallow"]',
        '["The light is going and the ford freezes after dusk", "No one has said out loud what the crown is paying", "The snow does not settle on the orchard behind the tavern"]',
        '[{"character": "Hilde Ironbrand", "note": "bearskin crusted with frost, axe loose in its ring"},
          {"character": "Ovin Sallow", "note": "breathing badly, both hands on the staff"}]');

INSERT INTO message (adventure_id, seq, character_id, narrator_id, text)
VALUES ('7a1c0f42-9d3e-4b6a-8f21-000000000001', 1, NULL,
        '7a1c0f42-9d3e-4b6a-8f21-000000000002',
        'The winter road comes over the last rise at the hour when the light goes blue. Below, at the ford, the Winter Tavern shows one lit window and a smoking chimney. Between you and it there is a mile of frozen ruts; behind it, over a wall of flat stones, a darkness the snow does not settle on.'),
       ('7a1c0f42-9d3e-4b6a-8f21-000000000001', 2,
        '7a1c0f42-9d3e-4b6a-8f21-000000000012', NULL,
        '*spits, and the spit freezes before it lands* "It is a door. Doors are the same everywhere. Come on, before the ford closes."'),
       ('7a1c0f42-9d3e-4b6a-8f21-000000000001', 3,
        '7a1c0f42-9d3e-4b6a-8f21-000000000013', NULL,
        '*leans on the iron-capped staff and does not move* "Look at the wall. The snow will not lie on it, and it has not for thirty years."');

UPDATE act
SET from_seq      = (SELECT MIN(seq) FROM message
                     WHERE adventure_id = '7a1c0f42-9d3e-4b6a-8f21-000000000001'),
    to_seq        = (SELECT MAX(seq) FROM message
                     WHERE adventure_id = '7a1c0f42-9d3e-4b6a-8f21-000000000001'),
    digest_to_seq = (SELECT MAX(seq) FROM message
                     WHERE adventure_id = '7a1c0f42-9d3e-4b6a-8f21-000000000001')
WHERE id = '7a1c0f42-9d3e-4b6a-8f21-000000000021';
