# Cyber-Powered PC
#### A cyber-powered PC builder for cyberpowerpc.com

## Why?

The same final build for a custom PC can be reached with different total amounts based on the starting point chosen on cyberpowerpc.com
<img width="773" alt="Screen Shot 2021-09-30 at 3 28 58 PM" src="https://user-images.githubusercontent.com/6538753/135551933-557ab7a9-4529-458c-b5ea-53e084baedbf.png">

## Install
Needs [mise](https://mise.jdx.dev) and the [Tauri system prerequisites](https://tauri.app/start/prerequisites/).
```bash
mise install
mise run build   # the app bundle lands in src-tauri/target/release/bundle
```

## Use
1. **Create build.** The store opens. Pick a PC, click Customize, choose your parts, then click **Review build** (bottom right). Tick the required parts, open **Also accept** to allow other parts in a slot (the cheapest one sold is used), and save. CPU and video card start ticked. If the CPU slot accepts alternatives, motherboard and cooler are never required, because the CPU decides them.
2. **Check prices now.** The app applies your build to every system in a hidden window. A system without a required part is skipped from then on; **Recheck skipped PCs** resets that. Saving a new build resets it too.
3. **Leave it running.** Closing the window keeps the app in the tray, and it checks once every 24 hours. Tick **Start at login** to survive reboots.
4. **Export history (CSV)** writes every price ever seen to your Downloads folder.

The table lists every PC of a check, with a column for each part that differs, sorting, filters and search. Hover a part to search it on PCPartPicker (opens in your browser) and type the price you find; the DIY column compares the totals. **Open configured** loads that PC on the site with those parts selected.

The main window charts the cheapest price at each check.

Confirm the price and parts on the site before buying.

#### Computers purchased so far using this program that I am aware of: 2
