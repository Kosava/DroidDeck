# Sigurnosni pregled DroidDecka, 28. decembar 2026.

Pregled se odnosi na reviziju `e8de9f0` i Arch paket `2.0.0.alpha.7-1`. Instalirani paket koristi Rust. Python implementacija i zasebno polkit pravilo pregledani su odvojeno. Prioriteti označavaju redoslijed preventivnih izmjena. Nema dokaza o kompromitaciji.

## Preporuke po prioritetu

1. **Visok prioritet za Python verziju.** U `waydroid_api.py:520–544` instalacija ARM podrške nakon administratorske potvrde može pokrenuti Python okruženje i skriptu iz korisničkog direktorija ili program pronađen preko PATH. Time administratorska operacija zavisi od koda koji se može promijeniti bez administratorskih prava. Ukloniti pokretanje iz korisničkog repozitorija i koristiti samo sistemski instaliran alat kojim upravlja administrator. Rust već koristi fiksnu putanju u `rust/src/setup.rs:198–203`. Provjeriti da odsustvo sistemskog alata prekida rad prije poziva pkexec.
2. **Srednji prioritet za Rust verziju.** U `rust/src/profiles.rs:166–208` kopija Android podataka je nešifrovana tar arhiva. Dozvole 0600 i isključivo kreiranje su dobre zaštite na sistemima koji ih poštuju. Administratorska kopija može obuhvatiti i privatne podatke aplikacija. U `rust/ui/main.slint:199–203` prije kopiranja objasniti sadržaj i preporučiti šifrovano odredište. Provjeriti stvarne dozvole prije upisa i upozoriti ako odredište ne podržava privatnu datoteku.
3. **Srednji prioritet ako je uključeno opciono polkit pravilo.** `polkit/50-droiddeck.rules:14–32` odobrava navedene operacije bez lozinke aktivnom lokalnom korisniku. To obuhvata i druge programe u istoj sesiji. Rust paket ne isporučuje pravilo. Uskladiti uputstva u `README.md` s Rust paketom i objasniti opseg prije ručne instalacije. Prisustvo zasebno instaliranog pravila nije potvrđeno.
4. **Nizak prioritet za privatnost.** `rust/src/settings.rs:23–29` i `rust/src/profiles.rs:64–69` koriste podrazumijevane dozvole za privremene datoteke. Ako su roditeljski direktoriji dostupni drugim korisnicima, vidljivost istorije aplikacija i imena profila zavisi od umask. Koristiti privatne direktorije i nove datoteke s režimom 0600. Testirati prvo snimanje i zamjenu uz umask 022.

## Prethodni incident s memorijom

U pregledanom kodu nema direktne promjene vlasništva nad persistent.sqlite. Rust funkcija za kopiranje kreira arhivu uz numeričke identifikatore vlasnika. Nije pronađena funkcija za vraćanje arhive. Uzrok ranije promjene vlasništva ostaje nepoznat. Pri vraćanju podataka treba očuvati izvorne UID i GID. Ne mijenjati vlasništvo cijelog Android direktorija na jednog korisnika.

## Provjere i granice

- U direktoriju rust, cargo test --locked --offline prošao je svih 16 testova. Testovi uključuju simuliranu sesiju i provjeru dozvola arhive.
- Na računaru je pacman -Qkk droiddeck prijavio 0 izmijenjenih od 11 stavki. SHA-256 instaliranog programa podudara se s lokalnim release artefaktom nakon uklanjanja simbola. Nije rađena nezavisna reprodukcija builda.
- Rust provjerava format naziva paketa u apps.rs i waydroid.rs. diagnostics.rs ograničava dužinu zapisa i kreira log u režimu 0600.
- Pregled je obuhvatio odabrane tokove u izvornom kodu i lokalne provjere. Nisu testirane stvarne administratorske instalacije, niti su provjereni aktuelni sigurnosni bilteni svih zavisnosti. cargo-audit nije bio instaliran.
