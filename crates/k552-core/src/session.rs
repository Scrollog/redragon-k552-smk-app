//! What the user edits (`draft`), what is in the keyboard (`device`) and what can be
//! restored (`snapshot`).

use crate::client::Client;
use crate::colors::{self, Rgb};
use crate::error::{Error, Result, RuleError};
use crate::lights::{EFFECT_PER_KEY, Lights, RESERVED};
use crate::macros::{self, Macro};
use crate::profile::{Backup, Profile};
use crate::protocol::{CELLS, Info, Number, OLD_LAYERS, Region, Status};
use crate::transport::Transport;
use crate::{keymap, rules};

/// The raw bytes of the four regions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Regions {
    pub settings: Vec<u8>,
    pub keymap: Vec<u8>,
    pub colors: Vec<u8>,
    pub macros: Vec<u8>,
}

impl Regions {
    pub fn get(&self, region: Region) -> &Vec<u8> {
        match region {
            Region::Settings => &self.settings,
            Region::Keymap => &self.keymap,
            Region::Colors => &self.colors,
            Region::Macros => &self.macros,
        }
    }

    pub fn get_mut(&mut self, region: Region) -> &mut Vec<u8> {
        match region {
            Region::Settings => &mut self.settings,
            Region::Keymap => &mut self.keymap,
            Region::Colors => &mut self.colors,
            Region::Macros => &mut self.macros,
        }
    }

    /// Mask of the regions that differ.
    pub fn diff(&self, other: &Regions) -> u8 {
        Region::ALL.iter().filter(|r| self.get(**r) != other.get(**r)).fold(0, |m, r| m | r.mask())
    }

    pub fn fits(&self, info: &Info) -> bool {
        Region::ALL.iter().all(|r| self.get(*r).len() == info.size(*r))
    }
}

/// Macros before the keys that use them; lights last.
const APPLY_ORDER: [Region; 4] = [Region::Macros, Region::Keymap, Region::Colors, Region::Settings];

pub struct Session<T: Transport> {
    client: Client<T>,
    info: Info,
    snapshot: Regions,
    device: Regions,
    draft: Regions,
    status: Option<Status>,
}

impl<T: Transport> Session<T> {
    /// Reads everything. Changes nothing in the keyboard.
    pub fn connect(transport: T) -> Result<Self> {
        let mut client = Client::new(transport);
        let info = client.info()?;
        let device = read_all(&mut client, &info)?;
        let status = if info.is_v2() { Some(client.status()?) } else { None };
        Ok(Session { client, info, snapshot: device.clone(), draft: device.clone(), device, status })
    }

    /// Notices an unplugged cable without sending anything.
    pub fn alive(&mut self) -> Result<()> {
        self.client.alive()
    }

    pub fn info(&self) -> &Info {
        &self.info
    }

    pub fn draft(&self) -> &Regions {
        &self.draft
    }

    pub fn device(&self) -> &Regions {
        &self.device
    }

    /// The last answer. Protocol 1 has none.
    pub fn status(&self) -> Option<Status> {
        self.status
    }

    /// Returns whether something changed.
    pub fn refresh_status(&mut self) -> Result<bool> {
        if !self.info.is_v2() {
            return Ok(false);
        }
        let now = Some(self.client.status()?);
        let changed = now != self.status;
        self.status = now;
        Ok(changed)
    }

    /// Edits not sent yet.
    pub fn pending(&self) -> u8 {
        self.draft.diff(&self.device)
    }

    /// Sent or not, changes that a power cut would lose.
    pub fn unsaved(&self) -> u8 {
        self.draft.diff(&self.snapshot)
    }

    // ------------------------------------------------------------- edits

    /// Every edit is checked as a whole, so the draft is always valid.
    fn edit(&mut self, change: impl FnOnce(&mut Regions, &Info) -> Result<(), RuleError>) -> Result<()> {
        self.draft = self.checked(change)?;
        Ok(())
    }

    fn checked(&self, change: impl FnOnce(&mut Regions, &Info) -> Result<(), RuleError>) -> Result<Regions> {
        let mut new = self.draft.clone();
        change(&mut new, &self.info)?;
        rules::check(&new, &self.device, &self.snapshot, &self.info)?;
        Ok(new)
    }

    pub fn set_key(&mut self, layer: usize, key: &str, code: u16) -> Result<()> {
        self.edit(|d, _| keymap::set_key(&mut d.keymap, layer, keymap::key(key)?, code))
    }

    pub fn swap_keys(&mut self, layer: usize, a: &str, b: &str) -> Result<()> {
        self.edit(|d, _| keymap::swap_keys(&mut d.keymap, layer, keymap::key(a)?, keymap::key(b)?))
    }

    pub fn set_color(&mut self, key: &str, color: Rgb) -> Result<()> {
        self.set_colors([(key, color)])
    }

    /// Also turns on the "one color per key" effect, or the colors would not show.
    pub fn set_colors<'a>(&mut self, list: impl IntoIterator<Item = (&'a str, Rgb)>) -> Result<()> {
        self.edit(|d, _| {
            for (key, color) in list {
                colors::set(&mut d.colors, keymap::key(key)?, color);
            }
            d.settings[0] = EFFECT_PER_KEY;
            Ok(())
        })
    }

    pub fn lights(&self) -> Lights {
        Lights::read(&self.draft.settings)
    }

    pub fn set_lights(&mut self, lights: Lights) -> Result<()> {
        self.edit(|d, _| {
            lights.write(&mut d.settings);
            Ok(())
        })
    }

    pub fn macros(&self) -> Result<Vec<Macro>> {
        Ok(macros::parse(&self.draft.macros, self.info.macros as usize)?)
    }

    pub fn set_macros(&mut self, list: &[Macro]) -> Result<()> {
        macros::validate(list, &self.info)?;
        self.edit(|d, info| {
            d.macros = macros::encode(list, info.macros as usize, info.size(Region::Macros))?;
            Ok(())
        })
    }

    pub fn profile(&self, name: &str) -> Result<Profile> {
        Ok(Profile::from_regions(name, &self.draft, &self.info)?)
    }

    /// What the draft would become. Changes nothing.
    pub fn try_profile(&self, profile: &Profile) -> Result<Regions> {
        self.checked(|d, info| profile.write_to(d, info))
    }

    pub fn load_profile(&mut self, profile: &Profile) -> Result<()> {
        self.draft = self.try_profile(profile)?;
        Ok(())
    }

    /// What the draft would become. Changes nothing.
    pub fn try_backup(&self, backup: &Backup) -> Result<Regions> {
        let mut new = backup.regions()?;
        if new.keymap.len() == OLD_LAYERS * CELLS * 2 {
            // a backup of protocol 1 fits in a keyboard with more layers
            keymap::add_layers(&mut new.keymap, self.info.size(Region::Keymap));
        }
        if !new.fits(&self.info) {
            return Err(Error::Unsupported("backup from another keyboard"));
        }
        // these bytes are never written
        new.settings[RESERVED].copy_from_slice(&self.draft.settings[RESERVED]);
        self.checked(|d, _| {
            *d = new;
            Ok(())
        })
    }

    pub fn load_backup(&mut self, backup: &Backup) -> Result<()> {
        self.draft = self.try_backup(backup)?;
        Ok(())
    }

    /// What is in the keyboard now, to store on the PC.
    pub fn backup(&self, created: &str) -> Backup {
        Backup::new(created, &self.info, &self.device)
    }

    /// Edits kept from before the keyboard was unplugged.
    pub fn adopt_draft(&mut self, draft: &Regions) -> Result<()> {
        if !draft.fits(&self.info) {
            return Err(Error::Unsupported("draft from another keyboard"));
        }
        self.edit(|d, _| {
            *d = draft.clone();
            Ok(())
        })
    }

    // ---------------------------------------------------------- keyboard

    /// Sends the edits. Temporary: they are lost when the keyboard loses power.
    pub fn apply(&mut self) -> Result<()> {
        rules::check(&self.draft, &self.device, &self.snapshot, &self.info)?;
        for region in APPLY_ORDER {
            let new = self.draft.get(region).clone();
            let pieces = rules::chunks(region, self.device.get(region), &new);
            if pieces.is_empty() {
                continue;
            }
            let pieces: Vec<(usize, &[u8])> = pieces.iter().map(|(at, d)| (*at, d.as_slice())).collect();
            if let Err(error) = self.client.write(region, &pieces) {
                // learn what is really there; the first error is the one that matters
                if let Ok(data) = self.client.read(region, 0, new.len()) {
                    *self.device.get_mut(region) = data;
                }
                return Err(error);
            }
            *self.device.get_mut(region) = new;
        }
        Ok(())
    }

    /// Stores the changes permanently. Returns the saved regions.
    pub fn save(&mut self) -> Result<u8> {
        self.save_regions(0)
    }

    /// Stores everything, for what was changed before this session: the keyboard cannot tell
    /// what is saved. The firmware skips the flash of what is already there.
    pub fn save_all(&mut self) -> Result<u8> {
        self.save_regions(Region::ALL.iter().fold(0, |m, r| m | r.mask()))
    }

    fn save_regions(&mut self, also: u8) -> Result<u8> {
        self.refresh_lights()?;
        self.apply()?;
        let mask = self.device.diff(&self.snapshot) | also;
        if mask != 0 {
            let changed: Vec<(Region, &[u8])> = Region::ALL
                .into_iter()
                .filter(|r| mask & r.mask() != 0)
                .map(|r| (r, self.device.get(r).as_slice()))
                .collect();
            self.client.save(&changed)?;
            self.snapshot = self.device.clone();
        }
        Ok(mask)
    }

    /// Gives the keyboard its own number. Permanent, and protocol 2 only.
    pub fn set_number(&mut self, number: Number) -> Result<()> {
        if !self.info.is_v2() || number == [0; 4] {
            return Err(Error::BadArgument);
        }
        self.info = self.client.set_number(number)?;
        Ok(())
    }

    /// Forgets the edits that could not be sent.
    pub fn drop_pending(&mut self) {
        self.draft = self.device.clone();
    }

    /// Goes back to the last known saved state.
    pub fn discard(&mut self) -> Result<()> {
        self.draft = self.snapshot.clone();
        self.apply()
    }

    /// Follows changes made with the Fn keys, which the keyboard saves by itself.
    /// Returns whether something changed.
    pub fn refresh_lights(&mut self) -> Result<bool> {
        let now = self.client.read(Region::Settings, 0, self.info.size(Region::Settings))?;
        if now == self.device.settings {
            return Ok(false);
        }
        for (i, &value) in now.iter().enumerate() {
            // protocol 1 saves all the settings; protocol 2 saves only what the key changed
            if !self.info.is_v2() || value != self.device.settings[i] {
                self.snapshot.settings[i] = value;
            }
            // keep only the edits that were not sent yet
            if self.draft.settings[i] == self.device.settings[i] {
                self.draft.settings[i] = value;
            }
        }
        self.device.settings = now;
        Ok(true)
    }

    /// Erases the saved data of these regions. Edits to them are dropped.
    pub fn factory_reset(&mut self, mask: u8) -> Result<()> {
        if mask == 0 || mask > Region::ALL.iter().fold(0, |m, r| m | r.mask()) {
            return Err(RuleError::OutOfRange("region mask").into());
        }
        let result = self.client.reset(mask);
        if matches!(result, Err(Error::Transport(_))) {
            return result;
        }
        // even after a timeout, show what is really there
        let now = read_all(&mut self.client, &self.info)?;
        for region in Region::ALL {
            let data = now.get(region);
            *self.device.get_mut(region) = data.clone();
            if mask & region.mask() != 0 && result.is_ok() {
                *self.snapshot.get_mut(region) = data.clone();
                *self.draft.get_mut(region) = data.clone();
            }
        }
        result
    }

    /// The keyboard disconnects and comes back with only what was saved.
    pub fn restart(mut self) -> Result<()> {
        self.client.restart()
    }
}

fn read_all<T: Transport>(client: &mut Client<T>, info: &Info) -> Result<Regions> {
    let mut read = |region| client.read(region, 0, info.size(region));
    Ok(Regions {
        settings: read(Region::Settings)?,
        keymap: read(Region::Keymap)?,
        colors: read(Region::Colors)?,
        macros: read(Region::Macros)?,
    })
}
