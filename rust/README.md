# DroidDeck 2.0 alpha 7

Port na Rust i Slint. Pokretanje iz korena projekta uz instaliran Rust i Cargo:

```sh
cd rust
cargo run --locked
```

Potrebni su instaliran Waydroid, systemd, GNU timeout i pkexec za pokretanje neaktivnog servisa. Na X11 je potreban i Weston. Pre probe zatvori Python izdanje da oba programa ne upravljaju istom sesijom.

Lista se osvežava približno svake četiri sekunde iz ~/.local/share/applications/waydroid.*.desktop. Pretraga obuhvata naziv i paket. Klik na ikonicu pokreće aplikaciju i po potrebi Android. Gašenje zaustavlja sesiju. DroidDeck zatvara Weston koji je sam pokrenuo tokom rada te instance. Ako zatvoriš DroidDeck dok Android radi, Weston ostaje otvoren.

## Profili

U bočnoj traci izaberi **Profil · Glavni**. Unesi naziv i klikni na **Napravi profil**. Klikni na novi profil i potvrdi prelazak. Za promenu naziva unesi novi naziv i klikni **Preimenuj izabrani**.

- **Glavni** koristi postojeći `$XDG_DATA_HOME`, najčešće `~/.local/share`. DroidDeck ne premešta postojeće fajlove.
- Novi profili imaju zasebne direktorijume `$XDG_DATA_HOME/droiddeck/profiles/<broj>`. Naziv i izbor profila čuvaju se u `$XDG_DATA_HOME/droiddeck/profiles.json`. Preimenovanje ne menja putanju.
- Svaki profil koristi svoj `waydroid/data`, prečice, omiljene aplikacije, istoriju i podešavanja. Glavni koristi `settings.json`, ostali `profile-<broj>.json`. Android slika, kontejner i sistemske izmene su zajednički. Profili nisu bezbednosna granica.
- Samo jedna sesija može biti aktivna. Sačuvaj rad pre potvrde. Ako Android radi, DroidDeck zaustavlja sesiju i pokreće izabrani profil. Ako je ugašen, promena ga neće pokrenuti. Ako pokretanje ne uspe, proveri koji je profil izabran pre ponovnog pokušaja.
- Za dodatne profile koristi DroidDeck za pokretanje aplikacija. Spoljne prečice i obična komanda `waydroid` ne prate izbor u DroidDecku. Ako je druga sesija već aktivna, izaberi profil koji joj odgovara ili ugasi tu sesiju.

### Rezervna kopija podataka

Ugasi Android. U menadžeru profila izaberi **Sačuvaj rezervnu kopiju** i odredišni direktorijum izvan podataka profila. Ako Android fajlovi zahtevaju posebne dozvole, opcija **Kopiraj kao administrator…** pokreće sistemski tar kroz pkexec. Arhiva je **nešifrovana** i može sadržati privatne podatke i prijave. Čuvaj je na zaštićenom mestu.

Arhiva obuhvata direktorijum `data/` izabranog profila. Sistemska slika, katalog profila, prečice i podešavanja DroidDecka nisu u arhivi. Automatsko vraćanje iz arhive nije uključeno. Pre upotrebe sa važnim nalozima proveri ponašanje na probnom profilu.

## Čarobnjak za Waydroid

Otvori **Podešavanja → Čarobnjak za Waydroid**. Ako Waydroid prijavi da nije inicijalizovan, dugme **Podesi Android** vodi direktno do provere sistema. Zaostale prečice na disku nisu potvrda da je Android instaliran. Provera čita stanje sistema. Administrativne operacije koriste pkexec.

1. U kartici **Sistem** proveri kernel, Binder i Waydroid. Ako Binder nije detektovan, proveri podršku u kernelu.
2. U kartici **Android** pokreni prvu instalaciju GAPPS slike. Traka prikazuje napredak trenutnog preuzimanja kad Waydroid prijavljuje količine u MB. **Ponovna instalacija** koristi `-f` i može obrisati aplikacije i podatke. Pre potvrde napravi rezervnu kopiju.
3. Vrati se na **Sistem** i uključi servis. Pokreni Android i otvori Play Store.
4. U kartici **Google** pročitaj ID, označi ga i kopiraj. Otvori Google stranicu preko dugmeta (potreban je xdg-open), nalepi ID i dovrši registraciju. DroidDeck ne čuva ID na disku i ne šalje ga Google-u.
5. Za opcionu ARM podršku ugasi Android i u kartici **ARM** izaberi libndk ili libhoudini. Potreban je `/usr/bin/waydroid-extras`. Lokalni klon waydroid_script nije podržan.

Tokom podešavanja sačekaj završetak komande pre zatvaranja programa.

## Kontrole

Desni klik na ikonicu otvara meni za omiljene aplikacije, pokretanje, zaustavljanje i deinstalaciju uz potvrdu. Dugmad Nazad, Početna i Nedavne rade dok je Android aktivan. Za navigaciju i zaustavljanje aplikacije pkexec može tražiti lozinku.

U Podešavanjima promeni temu ili sakrij prozor u sistemsku traku ako je dostupna. Tema i omiljene aplikacije se čuvaju u `$XDG_CONFIG_HOME/DroidDeck/settings.json` (podrazumevano `~/.config/DroidDeck/settings.json`). Klik na tray ikonicu ili ponovno pokretanje Rust izdanja prikazuje postojeći prozor. Zatvaranje prozora završava program.

## Provera

```sh
cargo test --locked
sh tests/session.sh
```

Druga komanda koristi simulirane Waydroid i systemctl komande. Za ručnu proveru na Waylandu i X11 pokreni aplikaciju iz ugašene sesije, proveri prikaz Android prozora, ugasi sesiju i ponovo je pokreni.

## Instalacije

Prevuci jedan ili više APK fajlova u prozor, pregledaj putanje na kartici Instalacije i potvrdi ili otkaži izbor.

Dugme „Instaliraj APK” otvara sistemski dijalog za izbor više fajlova. Android se po potrebi pokreće automatski. Izabrani fajlovi se obrađuju redom. Kartica „Instalacije” čuva dnevnik do zatvaranja programa. Sačekaj kraj instalacije pre zatvaranja.

Oznaka „Instalirano” zahteva izričit odgovor `Success` bez prepoznate greške. Kada Waydroid završi bez takve potvrde, proveri aplikaciju ili verziju u Androidu preko dugmeta „Otvori Android”.

## Prikaz i istorija

U **Podešavanjima** izaberi 1280 × 720, 1600 × 900 ili 1920 × 1080. Veličina se primenjuje pri sledećem pokretanju Westona na X11. Na Waylandu se koristi postojeći ekran. Dok Android radi, izaberi **Jedan prozor** ili **Zasebni prozori**, pa ugasi i ponovo pokreni Android. DroidDeck proverava vrednost svojstva `persist.waydroid.multi_windows` posle promene.

Kartica **Poslednje** prikazuje do osam aplikacija za koje je komanda pokretanja uspela. Redosled se pamti u podešavanjima. Dnevnik grešaka nalazi se u `$XDG_STATE_HOME/droiddeck/errors.log`, podrazumevano u `~/.local/state/droiddeck/errors.log`. Kada dostigne 512 KiB, program zadržava jednu prethodnu kopiju. Pre deljenja proveri da li poruke komandi sadrže privatne podatke.

## Lokalni Arch paket

Iz korena repozitorijuma, uz instalirane base-devel, cargo i Waydroid, pokreni

```sh
cd rust/packaging
makepkg -si
```

PKGBUILD koristi izvorni kod iz susednog direktorijuma. Paket postavlja komandu `droiddeck`, ikonicu i stavku menija. Ako je Python verzija dodata komandom `sh install.sh`, njena lokalna prečica može imati prednost. Ukloni je komandom `sh install.sh --ukloni` iz korena projekta. Paket ne menja polkit pravila. Za uklanjanje paketa koristi `sudo pacman -R droiddeck`.

### Provera Wayland prozora

Iz direktorijuma `rust`, uz labwc i dbus-run-session, možeš pokrenuti proveru u privatnoj grafičkoj sesiji bez fizičkog ekrana.

```sh
cargo build --locked
sh tests/wayland.sh target/debug/droiddeck
```

Test zahteva Python 3. Pokreće 12 procesa istovremeno i još tri uzastopno, proverava obradu zahteva za prikaz i ponovno pokretanje posle prekida. Ne inicijalizuje Android. Ova sesija nema sistemsku traku ni XWayland, pa su upozorenja o tim komponentama očekivana.

### Istovremene Android sesije

Na Waydroidu 1.6.3, `python3 tests/waydroid_instances.py` proverava dve grane instaliranog Waydroid koda uz simulirano zauzeto D-Bus ime i već aktivnu sesiju kontejnera. Test ne pokreće Android. I sa različitim direktorijumima podataka i Wayland ekranima servis odbija drugu sesiju. Opcija **Zasebni prozori** prikazuje aplikacije iz iste Android sesije.

### Upozorenje o memoriji

Dok DroidDeck radi i vidi aktivnu sesiju, proverava broj procesa i niti u Waydroid cgroup i nazive Android izveštaja SYSTEM_RESTART aktivnog profila. Upozorenje se prikazuje pri najmanje 6000 procesa i niti ukupno ili tri restarta za 180 sekundi. Provera zavisi od dostupnosti ovih podataka. To je upozorenje, a ne ograničenje memorije. Sačuvaj rad i ugasi Android ako se problem ponavlja.

Podešavanja i katalog profila čuvaju se sa dozvolama 0600. Stare JSON datoteke dobijaju privatne dozvole pri učitavanju. Rezervne kopije su nešifrovane.
