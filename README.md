# DroidDeck

DroidDeck je pokretač Android aplikacija za Waydroid na Linuxu. Aktivno izdanje koristi Rust i Slint.

## Lokalna instalacija

Instaliraj Rust, Cargo i Waydroid. Na X11 je potreban i Weston. Zatvori staru verziju DroidDecka pa iz korena projekta pokreni

```sh
sh install.sh
```

Skripta gradi Rust izdanje u release režimu, instalira ga u `~/.local/bin/droiddeck` i zamenjuje staru lokalnu prečicu. Lokalna instalacija ima prednost u meniju nad sistemskim paketom. Ažuriraj je ponovnim pokretanjem skripte. Komanda `sh install.sh --ukloni` uklanja lokalnu instalaciju i prečicu, a čuva podešavanja i Android podatke.

[Podešavanja, profili, testovi i Arch paket](rust/README.md)

## Prelazak sa Python izdanja

Python/PyQt6 izdanje je povučeno iz instalacije. Izvorni kod privremeno ostaje u repozitorijumu radi prelaska. Rust koristi postojeće Waydroid podatke glavnog profila i sopstvena JSON podešavanja. Stara Qt podešavanja se ne uvoze automatski. Za pojedine razvojne testove i dalje se koristi Python 3.
