use std::collections::HashMap;

use sqlx::{Sqlite, SqlitePool};
use uuid::Uuid;

use crate::backend::domain::adventure::{AdventureOrigin, AdventureStatus};
use crate::backend::persistence::adventure_persistence::update_adventure;
use crate::backend::{
    domain::{
        adventure::Adventure,
        character::{Character, CharacterStatus},
        lore::Lore,
        memory::{Act, ActStatus, CharacterCondition, Fact, State},
        message::Message,
        narrator::Narrator,
    },
    persistence::{
        act_persistence::upsert_act, adventure_persistence::insert_adventure,
        characters_persistence::insert_character, db::open_pool, error::PersistenceError,
        fact_persistence::upsert_facts, lore_persistence::insert_lore,
        message_persistence::insert_messages, narrator_persistence::insert_default_narrator,
        player_persistence::get_username, state_persistence::upsert_state,
    },
};
pub const DEFAULT_PLAYER_NAME: &'static str = "Wren Ashby";

pub struct SeedCharacter {
    pub name: &'static str,
    pub gender: &'static str,
    pub description: &'static str,
    pub backstory: &'static str,
    pub identity_prompt: &'static str,
    pub current_outfit: &'static str,
    pub status: &'static str,
    pub traits: &'static [&'static str],
    pub tags: &'static [&'static str],
    pub relations: &'static [(&'static str, &'static str)],
    /// A two-exchange transcript in the character's voice. Empty means the seed
    /// ships without one and the prompt falls back to traits alone.
    pub message_example: &'static str,
}

pub struct SeedPlayer {
    pub name: &'static str,
    pub gender: &'static str,
    pub headline: &'static str,
    pub backstory: &'static str,
    pub identity_prompt: &'static str,
    pub current_outfit: &'static str,
}

pub const SEED_PLAYER: SeedPlayer = SeedPlayer {
    name: DEFAULT_PLAYER_NAME,
    gender: Character::PLACEHOLDER_GENDER,
    headline: "Courier, one crossing short of home",
    backstory: "Carries other people's business across water: parcels, letters, the odd \
                sealed box. Takes the crossings nobody else will take and does not ask \
                what is inside.",
    identity_prompt: "man in his early thirties, short dark hair, unshaven jaw, weathered \
                      face, canvas travelling coat, painterly illustration, cold river \
                      light",
    current_outfit: "salted canvas coat over a wool jumper, scarf wound twice, travel \
                     satchel across the chest",
};

pub struct SeedAct {
    pub goal: &'static str,
    pub trigger: Option<&'static str>,
    pub status: ActStatus,
}

pub struct SeedFact {
    pub subject: &'static str,
    pub fact: &'static str,
}

pub struct SeedMessage {
    /// `None` is the narrator; `Some(name)` must match a seed character.
    pub speaker: Option<&'static str>,
    pub text: &'static str,
}

pub struct SeedState {
    pub day: &'static str,
    pub place: &'static str,
    pub place_description: &'static str,
    pub open_threads: &'static [&'static str],
    pub character_conditions: &'static [(&'static str, &'static str)],
}

pub struct SeedAdventure {
    pub title: &'static str,
    pub description: &'static str,
    pub genre: Option<&'static str>,
    pub tone: Option<&'static str>,
    pub tags: &'static [&'static str],
    pub lore: &'static str,
    pub characters: &'static [SeedCharacter],
    pub acts: &'static [SeedAct],
    pub state: SeedState,
    pub facts: &'static [SeedFact],
    pub messages: &'static [SeedMessage],
}

pub const SEED_ADVENTURES: &[SeedAdventure] = &[
    SeedAdventure {
        title: "The Ghost Light",
        description: "A harbour keeper and a salvage captain row out to a ship that sank \
                      ten years ago. They carry one rusted candle that has to be lit on \
                      its deck.",
        genre: Some("supernatural"),
        tone: Some("calm"),
        tags: &["supernatural", "calm", "short"],
        lore: "The Mercy sank ten years ago with all hands and no lantern. It returns at \
               night, dark and silent. The harbour office keeps one rusted candle from the \
               ship. The rule is to light it on the Mercy's deck. Then the ship goes back \
               under.",
        characters: &[
            SeedCharacter {
                name: "Nell Rourke",
                gender: "female",
                description: "Harbour keeper. Keeps the rusted candle in the office.",
                backstory: "Nell has kept the harbour records for ten years. She has the \
                            only candle from the Mercy and knows the rule for lighting it.",
                identity_prompt: "woman in her forties, dark hair tied back, weathered \
                                  face, wool coat, painterly illustration, night harbour \
                                  light",
                current_outfit: "heavy wool coat over a harbour uniform, lantern in one \
                                 hand",
                status: "active",
                traits: &["Follows the harbour rules", "Keeps the candle box locked"],
                tags: &["protagonist", "grounded"],
                relations: &[("Dell Marrow", "Hired him for the crossing")],
                message_example: r#"You: "Do we light it on the dock?"

Nell: "No. It has to be lit on the ship's deck. That is the rule."

You: "And if we light it here?"

Nell: *closes the candle box* "Then we waste the only candle and the Mercy comes back tomorrow." ((one candle, one trip))"#,
            },
            SeedCharacter {
                name: "Dell Marrow",
                gender: "male",
                description: "Salvage captain. Rows the boat and asks questions.",
                backstory: "Dell salvages wrecks along the coast. He took the crossing for \
                            the fee and does not believe in ghosts.",
                identity_prompt: "broad man in his fifties, grey beard, oilskin coat, rope \
                                  burns on his hands, painterly illustration, night harbour \
                                  light",
                current_outfit: "oilskin coat, wool cap, oars over one shoulder",
                status: "active",
                traits: &["Does not believe in ghosts", "Rows without complaining"],
                tags: &["ally"],
                relations: &[("Nell Rourke", "Works for her")],
                message_example: r#"You: "Are you coming aboard?"

Dell: *takes the oars* "Somebody has to row. You take the candle and do not drop it."

You: "What about the ghost?"

Dell: "The ghost wants the candle lit. That makes him the only one here on our side." ((as far as I know))"#,
            },
            SeedCharacter {
                name: "Tam Voss",
                gender: "male",
                description: "Ghost of the Mercy's keeper.",
                backstory: "Tam went down with the Mercy ten years ago. He stays on the deck \
                            until the rusted candle is lit.",
                identity_prompt: "pale gaunt man, wet grey coat, dark hair plastered to his \
                                  face, hollow eyes, faintly translucent, painterly \
                                  illustration, moonlight",
                current_outfit: "rusted keeper's coat, soaked through, no hat",
                status: "active",
                traits: &["Speaks plainly", "Cannot leave the ship"],
                tags: &["ally"],
                relations: &[("Nell Rourke", "Knows her by name")],
                message_example: r#"You: "Are you the one who keeps the light?"

Tam: *stands in the bow, grey and wet* "I was the keeper. Ten years and the candle never came back."

You: "The holder is rusted."

Tam: "Turn the candle a quarter turn. Then light it and I can go." ((please))"#,
            },
        ],
        acts: &[
            SeedAct {
                goal: "Light the rusted candle on the deck of the ghost ship.",
                trigger: Some("The rusted candle is seated in the holder and the ship waits."),
                status: ActStatus::Active,
            },
            SeedAct {
                goal: "Row back to the harbour before the Mercy goes under.",
                trigger: Some("The candle is lit and the Mercy starts to sink."),
                status: ActStatus::Unstarted,
            },
            SeedAct {
                goal: "Record the Mercy's last voyage in the harbour log.",
                trigger: Some("Nell asks what to write in the log."),
                status: ActStatus::Unstarted,
            },
        ],
        state: SeedState {
            day: "Night, low tide",
            place: "Foredeck of the Mercy",
            place_description: "a wet deck under dead air, the rail soft with rot and the \
                                sea flat and black past it",
            open_threads: &[
                "The rusted candle is in the holder but not lit",
                "The Mercy returns every night until the candle burns",
            ],
            character_conditions: &[("Nell Rourke", "cold hands from the rowing")],
        },
        facts: &[
            SeedFact {
                subject: "The rusted candle",
                fact: "Is the only candle from the Mercy. It must be lit on the ship's deck \
                       to send the ship back under.",
            },
            SeedFact {
                subject: "The ghost ship Mercy",
                fact: "Sank ten years ago with all hands and no lantern. It returns at night.",
            },
            SeedFact {
                subject: "Tam Voss",
                fact: "Is the ghost of the Mercy's keeper. He stays on the deck until the \
                       candle is lit.",
            },
        ],
        messages: &[
            SeedMessage {
                speaker: None,
                text: "The harbour is dark. The Mercy sits forty metres out with no sails \
                       and no lantern. Nell sets the rusted candle box on the dock.",
            },
            SeedMessage {
                speaker: Some("Nell Rourke"),
                text: "The candle is from the Mercy. It has been in the harbour office for \
                       ten years. It goes in the holder on the foredeck.",
            },
            SeedMessage {
                speaker: Some("Dell Marrow"),
                text: "Ten years and no one has lit it?",
            },
            SeedMessage {
                speaker: Some("Nell Rourke"),
                text: "Ten years and no one would row out. One candle, one trip.",
            },
            SeedMessage {
                speaker: None,
                text: "Dell takes the oars. A man appears in the bow of the boat, grey and \
                       wet, sitting where no one sat a moment ago.",
            },
            SeedMessage {
                speaker: Some("Tam Voss"),
                text: "The lantern stand is on the foredeck. The candle goes in the rusted \
                       holder. Do not light it before it is seated.",
            },
            SeedMessage {
                speaker: Some("Dell Marrow"),
                text: "You are the ship's keeper.",
            },
            SeedMessage {
                speaker: Some("Tam Voss"),
                text: "I was. I am still on the ship. Light the candle and we are both done.",
            },
            SeedMessage {
                speaker: None,
                text: "The boat reaches the Mercy. The rope is tied. The deck is wet but \
                       solid. The rusted holder is at the bow, empty.",
            },
            SeedMessage {
                speaker: Some("Dell Marrow"),
                text: "The candle does not fit. It is too wide.",
            },
            SeedMessage {
                speaker: Some("Tam Voss"),
                text: "Turn it a quarter turn clockwise. The holder is warped.",
            },
            SeedMessage {
                speaker: None,
                text: "The candle seats with a click. Nell passes you the lighter. The wind \
                       drops and the ship is quiet.",
            },
            SeedMessage {
                speaker: Some("Nell Rourke"),
                text: "The candle is in the holder. Light it and the Mercy goes back under.",
            },
            SeedMessage {
                speaker: Some("Tam Voss"),
                text: "Light it. I will wait.",
            },
        ],
    },
    SeedAdventure {
        title: "The Last Crossing",
        description: "A river ferry keeper has one crossing left before the season closes. \
                      She will not say who the bell on the far bank is ringing for.",
        genre: Some("drama"),
        tone: Some("tense"),
        tags: &["drama", "tense", "solo"],
        lore: "The ferry at Hallow Ford runs one crossing at dusk and closes when the \
               river ices. The keeper rows alone and takes one passenger at a time. A bell \
               on the far bank rings when a crossing is expected. It has not rung since \
               the spring flood, when the keeper lost her brother on the water.",
        characters: &[SeedCharacter {
            name: "Sable Quint",
            gender: "female",
            description: "Ferry keeper at Hallow Ford, alone on the water since spring.",
            backstory: "Sable has run the ferry for nineteen years. Her brother took the \
                            oar the night of the spring flood and did not come back. She has \
                            not let anyone else row since.",
            identity_prompt: "woman in her fifties, cropped iron-grey hair, deep \
                                  weather lines, broad hands, dark green oilskin, painterly \
                                  illustration, dusk river light",
            current_outfit: "dark green oilskin coat, wool scarf wound twice, one oar \
                                 held across her knees",
            status: "active",
            traits: &["Rows alone", "Answers a question with a question"],
            tags: &["companion", "grounded"],
            relations: &[],
            message_example: r#"You: "Who is the second oar for?"

Sable: *looks at the empty seat, then at the water* "Nobody. It balances the boat."

You: "It is a spare, then."

Sable: "It is a spare." *sets the oar down where it was* "Ask me something else, and ask it before the bell rings.""#,
        }],
        acts: &[
            SeedAct {
                goal: "Take the last crossing of the season before the river closes.",
                trigger: Some(
                    "Sable unties the ferry at dusk and will not wait for another passenger.",
                ),
                status: ActStatus::Active,
            },
            SeedAct {
                goal: "Find out who the bell on the far bank is ringing for.",
                trigger: Some("Halfway across, the far bank bell rings once."),
                status: ActStatus::Unstarted,
            },
            SeedAct {
                goal: "Decide whether to take the oar when Sable offers it.",
                trigger: Some("Sable lets go of the oar and lets the current take the boat."),
                status: ActStatus::Unstarted,
            },
        ],
        state: SeedState {
            day: "Dusk, the last ferry of the season",
            place: "North dock at Hallow Ford",
            place_description: "a plank dock glazed with frost, the river black and the far \
                                bank lost in mist",
            open_threads: &[
                "The ferry runs once more before the river ices",
                "Sable has not let anyone else row since the spring flood",
            ],
            character_conditions: &[(
                "Sable Quint",
                "has not slept through a night since the flood",
            )],
        },
        facts: &[
            SeedFact {
                subject: "The Hallow Ford ferry",
                fact: "Runs one crossing at dusk and closes until the spring thaw.",
            },
            SeedFact {
                subject: "Sable Quint",
                fact: "Lost her brother on the water in the spring flood and rows alone since.",
            },
            SeedFact {
                subject: "The far bank bell",
                fact: "Rings only when a crossing is expected. It has not rung since the flood.",
            },
        ],
        messages: &[
            SeedMessage {
                speaker: None,
                text: "The north dock is grey with rain. The ferry is tied up with a rope \
                       already dark with water, and the river runs high and quiet past it.",
            },
            SeedMessage {
                speaker: Some("Sable Quint"),
                text: "One crossing. Then the river closes and you walk back the way you \
                       came.",
            },
            SeedMessage {
                speaker: Some(DEFAULT_PLAYER_NAME),
                text: "I need to be on the far bank before dark.",
            },
            SeedMessage {
                speaker: Some("Sable Quint"),
                text: "*checks the rope, not the passenger* Then get in and keep your \
                       hands where I can see them. The river is not the only thing out \
                       here tonight.",
            },
            SeedMessage {
                speaker: None,
                text: "The ferry slides out from the dock. The oar creaks once and then \
                       finds its rhythm. There is a second oar lying in the boat, dry, and \
                       no one sitting where it could be used.",
            },
            SeedMessage {
                speaker: Some(DEFAULT_PLAYER_NAME),
                text: "Who is the second oar for?",
            },
            SeedMessage {
                speaker: Some("Sable Quint"),
                text: "*does not look away from the water* It balances the boat. Ask me \
                       something else, and ask it before the bell rings.",
            },
            SeedMessage {
                speaker: None,
                text: "Halfway across, the far bank is only a darker line. A bell rings \
                       once from somewhere on the other side, clear across the water. \
                       Sable's hands stop on the oar.",
            },
            SeedMessage {
                speaker: Some("Sable Quint"),
                text: "That bell has not rung since the flood. Sit still and let me think \
                       about who is expecting us.",
            },
        ],
    },
];

pub fn seed_titles() -> Vec<&'static str> {
    SEED_ADVENTURES.iter().map(|seed| seed.title).collect()
}

pub fn find_seed(title: &str) -> Option<&'static SeedAdventure> {
    SEED_ADVENTURES
        .iter()
        .find(|seed| seed.title.eq_ignore_ascii_case(title))
}

pub async fn run_seeds(db_path: &str) -> Result<Vec<Adventure>, PersistenceError> {
    let pool = open_pool(db_path).await?;

    let mut created = Vec::with_capacity(SEED_ADVENTURES.len());
    for seed in SEED_ADVENTURES {
        let adventure = seed_pool(&pool, seed).await?;
        created.push(adventure);
    }

    pool.close().await;
    Ok(created)
}

pub async fn seed_one(db_path: &str, title: &str) -> Result<Uuid, PersistenceError> {
    let seed = find_seed(title).ok_or_else(|| PersistenceError::InvalidAdventure {
        adventure: title.to_string(),
        reason: format!("no such seed; available: {}", seed_titles().join(", ")),
    })?;

    let pool = open_pool(db_path).await?;
    let adventure = seed_pool(&pool, seed).await?;
    pool.close().await;

    Ok(adventure.id)
}

async fn seed_pool(pool: &SqlitePool, seed: &SeedAdventure) -> Result<Adventure, PersistenceError> {
    let mut tx = pool.begin().await?;
    let adventure = seed_connection(&mut tx, seed).await?;
    tx.commit().await?;

    Ok(adventure)
}

async fn seed_connection(
    tx: &mut sqlx::Transaction<'static, Sqlite>,
    seed: &SeedAdventure,
) -> Result<Adventure, PersistenceError> {
    let adventure_id = Uuid::new_v4();
    let tags: Vec<String> = seed.tags.iter().map(|t| t.to_string()).collect();
    let author = get_username(&mut *tx).await?;
    let adventure_summary = insert_adventure(
        &mut *tx,
        adventure_id,
        seed.title,
        seed.description,
        seed.tone.unwrap_or_default(),
        &author,
        tags,
    )
    .await?;
    let provenance = adventure_summary.provenance.clone();

    let narrator_id = Uuid::new_v4();
    insert_default_narrator(&mut *tx, narrator_id, adventure_summary.id).await?;

    let lore_id = Uuid::new_v4();
    let lore = Lore::new(lore_id, seed.lore);
    insert_lore(&mut *tx, adventure_summary.id, &lore).await?;

    let mut ids_by_name: HashMap<&str, Uuid> = HashMap::with_capacity(seed.characters.len());
    let mut characters: Vec<Character> = Vec::with_capacity(seed.characters.len() + 1);

    for seed_character in seed.characters {
        let character_id = Uuid::new_v4();
        let mut character = Character::new(
            character_id,
            seed_character.name.to_string(),
            seed_character.gender.to_string(),
            adventure_summary.id,
            seed_character.description,
            seed_character.backstory,
            CharacterStatus::Present,
            false,
        )
        .with_appearance(seed_character.identity_prompt)
        .with_appearance_current_outfit(seed_character.current_outfit);

        for trait_ in seed_character.traits {
            character.add_trait((*trait_).to_string());
        }
        for tag in seed_character.tags {
            character.add_tag((*tag).to_string());
        }

        if !seed_character.message_example.is_empty() {
            character.message_example = Some(seed_character.message_example.to_string());
        }

        if ids_by_name
            .insert(seed_character.name, character_id)
            .is_some()
        {
            return Err(PersistenceError::invalid_seed(
                seed,
                format!(
                    "character `{}` is listed more than once",
                    seed_character.name
                ),
            ));
        }

        characters.push(character);
    }

    let player = Character::new(
        Uuid::new_v4(),
        SEED_PLAYER.name.to_string(),
        SEED_PLAYER.gender.to_string(),
        adventure_summary.id,
        SEED_PLAYER.headline,
        SEED_PLAYER.backstory,
        CharacterStatus::Present,
        true,
    )
    .with_appearance(SEED_PLAYER.identity_prompt)
    .with_appearance_current_outfit(SEED_PLAYER.current_outfit);
    characters.push(player);

    // Relations are free text on the character row, so they must be set before the
    // insert; the cast is only used to catch a seed that points at an unknown name.
    for (seed_character, character) in seed.characters.iter().zip(characters.iter_mut()) {
        for (target_name, relation) in seed_character.relations {
            if !ids_by_name.contains_key(*target_name) {
                return Err(PersistenceError::unknown_seed_character(seed, target_name));
            }

            character.add_relation(format!("{relation}: {target_name}"));
        }
    }

    for character in &characters {
        insert_character(&mut *tx, adventure_summary.id, character).await?;
    }

    let mut active_act_id: Option<Uuid> = None;
    for (ordinal, seed_act) in seed.acts.iter().enumerate() {
        let mut act = Act::new(adventure_summary.id, ordinal as u16, seed_act.goal)
            .with_status(seed_act.status);
        if let Some(trigger) = seed_act.trigger {
            act = act.with_trigger(trigger);
        }
        upsert_act(&mut *tx, &act).await?;

        if seed_act.status == ActStatus::Active {
            active_act_id = Some(act.id);
        }
    }

    active_act_id.ok_or_else(|| {
        PersistenceError::invalid_seed(seed, "no active act declared for the adventure")
    })?;

    let state = State::new(Uuid::new_v4(), adventure_summary.id)
        .with_day(seed.state.day.to_string())
        .with_place(seed.state.place.to_string())
        .with_place_description(seed.state.place_description.to_string())
        .with_characters_present(
            characters
                .iter()
                .filter_map(|c| (!c.is_player).then_some(c.name.clone()))
                .collect(),
        )
        .with_open_threads(
            seed.state
                .open_threads
                .iter()
                .map(|t| t.to_string())
                .collect(),
        )
        .with_character_conditions(
            seed.state
                .character_conditions
                .iter()
                .map(|(character, note)| CharacterCondition::new(*character, *note))
                .collect(),
        );
    upsert_state(&mut *tx, &state).await?;

    let facts: Vec<Fact> = seed
        .facts
        .iter()
        .map(|seed_fact| Fact::new(seed_fact.subject, seed_fact.fact))
        .collect();
    upsert_facts(&mut *tx, adventure_summary.id, &facts).await?;

    let mut seeded_messages = Vec::with_capacity(seed.messages.len());
    for seed_message in seed.messages {
        let message = match seed_message.speaker {
            None => Message::new(
                adventure_summary.id,
                None,
                Some(narrator_id),
                seed_message.text,
                false,
            ),
            Some(name) => {
                let character = characters
                    .iter()
                    .find(|c| c.name.eq_ignore_ascii_case(name))
                    .ok_or_else(|| PersistenceError::unknown_seed_character(seed, name))?;
                Message::new(
                    adventure_summary.id,
                    Some(character.id),
                    None,
                    seed_message.text,
                    false,
                )
            }
        };

        seeded_messages.push(message);
    }
    insert_messages(&mut *tx, &seeded_messages).await?;

    let narrator = Narrator::new(narrator_id, adventure_id, "NARRATOR", "");
    let mut adventure = Adventure::new(
        adventure_summary.id,
        adventure_summary.title,
        adventure_summary.headline,
        narrator,
        adventure_summary.tone,
        lore,
        AdventureStatus::Private,
        adventure_summary.created_at,
        adventure_summary.updated_at,
    )
    .with_provenance(provenance)
    .with_origin(AdventureOrigin::Seeded);
    adventure.add_tags(seed.tags.iter().map(|t| t.to_string()).collect());
    for character in characters {
        adventure.add_character(character);
    }

    update_adventure(&mut *tx, &adventure).await?;
    Ok(adventure)
}
