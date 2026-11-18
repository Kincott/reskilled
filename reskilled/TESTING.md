# Reskilled: in-game checklist

The unit and hook tests cover the rules; this list covers what only the game shows. Run it on the commit you mean to
release, in a fresh world, then on a dedicated server.

## Build

Needs launcher 0.2.70 or newer. The first time, and after changing the registry crates, pin them:

```sh
~/Applications/horizon/horizon-launcher native-lock reskilled/mod
```

Then pack the mod, install it in the instance by hand (`horizon-native-mods/`, turned on in `horizon-mods.txt`), build
the instance's native mods and start it. Building a folder (`native-build reskilled/mod`) compiles the code only:
the data and English come from the installed `.hmod`.

```sh
I=~/.local/share/horizon/instances/skills-dev
(cd reskilled/mod && cargo horizon-mod build)
mkdir -p "$I/horizon-native-mods" && cp reskilled/mod/target/horizon-mod/reskilled.hmod "$I/horizon-native-mods/"
grep -q '^mod.reskilled:true' "$I/horizon-mods.txt" 2>/dev/null || echo 'mod.reskilled:true' >> "$I/horizon-mods.txt"
~/Applications/horizon/horizon-launcher native-build --instance skills-dev --trust-native-code
~/Applications/horizon/horizon-launcher play --instance skills-dev --world reskilled-test --creative
```

The log says "Reskilled loaded 8 skills, 40 perks, ..." once the data is in; "loaded 0 skills" means its data
folders were not read.

In the new world, `/gamemode survival` and `/xp add @s 200 levels`.

## Single player

Window and raising
- [ ] K opens the window on Home; `/skills open` does too. Home shows your name, Steve (his eyes follow the mouse),
      the counts, and all eight skills under Fighting, Working and Roaming, Building among them.
- [ ] Each skill tab opens its road; a tab with points to spend has a gold pip. The Options tab's Done returns to
      the tab you came from.
- [ ] A road: gear marks above it (hover: what and at which level), perks below; hovering a perk shows its
      tooltip and puts it in the dock; clicking keeps it there. Unlock in the dock buys a ready perk and does
      nothing for a locked one (hover it: it says why).
- [ ] A raise takes the shown price in XP levels. Shift-click raises 5, Ctrl-click raises as many as you can pay.
- [ ] Holding Shift or Ctrl shows where the raise leads and its price.
- [ ] Clicking raise many times fast never takes more levels than the skill went up by (the same-tick fix).
- [ ] A focus area can be added with the Focus button by its heading on Home; the first is free.
- [ ] On a big screen (a low GUI scale) the window keeps its size, in the middle with its tabs.
- [ ] With the GUI scale set so the screen is 320 wide, Home, every road and Options fit (Options make one column
      that scrolls).

Perks
- [ ] Buying a perk spends its points; switching it off works as the server rules say.
- [ ] Area (in the dock) on an owned Hearth, Home Ward, Safe Haven or Green Aura draws its box in the world (glowing edges,
      faint walls, the perk's colour) around your bed, or around you for Green Aura; Area again hides it.
- [ ] Hovering a perk shows its description.

Locks
- [ ] An iron pickaxe's tooltip shows the padlock and "Mining 8"; breaking with it below 8 is refused with that line.
- [ ] Locked armor: right-click, shift-click, number key and dragging onto the slot each end with it off and back
      where it came from.
- [ ] Full inventory, locked chestplate worn, `/skills reset @s`: it drops at your feet, and only one drops.
- [ ] Locked mount and locked menu (e.g. an enchanting table) are refused.
- [ ] An anvil result you can't use yet (e.g. a sword above your Melee): the first click shows a warning over
      the anvil with what it needs; a second click takes it. "Warn me next time" off stops the warning; Options >
      Anvil warning turns it back on.
- [ ] Below Gathering 8, an iron axe cannot strip a log, an iron shovel cannot make a path and an iron hoe cannot
      till; a refused TNT (below Mining 10) stays in the hand, all of it, with no ghost item.
- [ ] `/gamemode creative` ignores locks; going back to survival takes off locked gear worn meanwhile.

Mechanic perks
- [ ] Salvage: a placed glass block drops glass. A placed shulker box with items in it drops with its items.
      A placed bed and a placed door each drop one, whichever half is broken.
- [ ] Replant: a ripe wheat crop broken comes back as a seedling, one seed fewer in the drops.
- [ ] Bountiful Rows / Timber Sense: planting a potato (or placing a log) and breaking it at once never gives
      two; a crop that grew still can.
- [ ] Last Breath (Defense 16, Agility 12): a killing blow at any health leaves you at half a heart, then not
      again for 5 minutes; `/kill` still kills.
- [ ] Last Breath's dock on the Defense road says "Ready", and after a save "Ready in 4:59" counting down; it
      keeps counting after leaving and rejoining.
- [ ] Home perks: set a bed, then check Hearth near it, Home Ward against a creeper, Safe Haven at night.
- [ ] Restful Sleep: poisoned, get into bed: the poison lifts (no waking from its damage). Leave early: it comes
      back. Sleep the night through: it is gone and you are fully healed.

Server rules and persistence
- [ ] On the Options tab, as an operator, the Server rules change in game and survive a reload of the world; as a
      player they are greyed with "Only operators can change these." and clicks do nothing. Hovering a row
      explains it in the box above Defaults and Done.
- [ ] Skills survive quitting and reopening the world, `/reload`, and death.
- [ ] Under "doing" earning, mining with a pickaxe climbs Mining; placing and breaking one block repeatedly does not
      climb Building.

## Dedicated server

```sh
~/Applications/horizon/horizon-launcher native-build reskilled/native --server-output <dir> --trust-native-code
```

- [ ] A client with the mod joins: the screen, tooltips and raises work as in single player.
- [ ] A second client without the mod joins: `/skills` lists its skills, `/skills raise mining` works, and a locked
      action is refused with a red "Needs" line on the action bar.
- [ ] Parties: `/skills party create`, `invite`, `join`; with sharing on "parties", the lower player sees the higher
      level, and gets their own back on `leave`.
- [ ] A non-operator cannot change the server rules; an operator can.
- [ ] The server log has no Reskilled warnings.
