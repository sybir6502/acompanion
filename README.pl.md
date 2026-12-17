# acompanion

[English](README.md) | **Polski**

Program dla muzyka (np. wokalisty) do sesji nagraniowej z
[recorderem](https://github.com/sybir6502/recorder) w sieci lokalnej. Muzyk nie wpisuje
adresów ani portów: program sam znajduje recorder w sieci, wysyła mu mikrofon i odtwarza
w słuchawkach miks, który przychodzi z powrotem.

## Co jest w oknie

- **Twoje imię**: tak recorder podpisze Twoje ścieżki (domyślnie nazwa komputera).
- **Znalezione sesje**: projekty recorderów działających w sieci. „Dołącz” wysyła dźwięk na
  wolne wejście recordera. Program zapamiętuje projekt i przy następnym uruchomieniu
  dołącza do niego sam, gdy go znajdzie. „Rozłącz” kończy wysyłanie.
- **Lampka**: czerwone „NAGRYWANIE”, gdy realizator nagrywa, zielone „odtwarzanie” albo
  „stop”, z zegarem utworu.
- **Wysyłam**: 1 kanał (sam mikrofon, jedna ścieżka w recorderze) albo 2 kanały (np. wokal
  i gitara).
- **Mikrofon**: poziom tego, co wysyłasz. Czerwone znaczy za głośno - przycisz wzmocnienie
  w interfejsie audio.
- **Miks** i **Ja**: głośność w słuchawkach tego, co przychodzi z recordera, i własnego
  głosu. Swój głos słyszysz bez opóźnienia sieci. Dwuklik ustawia 0 dB.
- Na dole: stan połączenia (bufor, zgubione pakiety, ping).

Wejścia `in_1`/`in_2` program sam podłącza do pierwszych wejść karty, a wyjścia
`out_l`/`out_r` do jej wyjść. Inne połączenie można ustawić w qpwgraph.

## Opóźnienie odsłuchu

Własny głos w słuchawkach przechodzi przez kartę dźwiękową i komputer. Opóźnienie zależy
głównie od bufora dźwięku PipeWire. Domyślny to zwykle 1024 próbki: około 21 ms w każdą
stronę, co już słychać. Dlatego program prosi PipeWire o bufor 128 próbek (2,7 ms) na
czas swojego działania. Ustawienie dotyczy całego dźwięku komputera, ale tylko dopóki
acompanion działa; po zamknięciu PipeWire wraca do swojego. Jeśli komputer nie nadąża
(przerwy w dźwięku), program zapisuje dwa razy większy bufor i prosi o ponowne
uruchomienie. Obecny bufor widać na dole okna.

## Wymagania

Ubuntu z PipeWire, pakiety `pipewire-jack`, `libjack-jackd2-dev`, `build-essential`,
`git` i Rust (stable, przez `rustup`). Recorder i ten program muszą mówić tą samą wersją
protokołu (teraz 4), więc oba buduje się z aktualnych źródeł.

## Instalacja

```bash
git clone https://github.com/sybir6502/acompanion.git
cd acompanion
./install.sh
```

Skrypt buduje program i dodaje go do menu programów (z ikoną). Bez instalacji:
`cargo build --release` i `pw-jack target/release/acompanion`.

## Gdy recorder się nie pokazuje

- Oba komputery muszą być w tej samej sieci lokalnej (ta sama sieć Wi-Fi albo kabel).
- Recorder ogłasza się na porcie UDP 9499. Jeśli działa zapora (`ufw`), trzeba go
  wpuścić: `sudo ufw allow 9499/udp` (i porty wejść recordera, domyślnie 9501-9504, na
  komputerze z recorderem).
- Obie strony muszą mieć tę samą częstotliwość próbkowania (zwykle 48000 Hz); program
  mówi, gdy jest inaczej.

## Dla programisty

Protokół i biblioteka sieciowa `netaudio` są w repozytorium recordera (zależność z gita,
opis: `docs/PROTOCOL.md` recordera). Żeby budować z lokalną kopią recordera obok (np.
przed wysłaniem zmian protokołu), utwórz `.cargo/config.toml`:

```toml
[patch."https://github.com/sybir6502/recorder"]
netaudio = { path = "../recorder/crates/netaudio" }
```

Budowa: `src/audio.rs` (klient JACK przez cały czas działania; części sieciowe dostaje
kolejką), `src/link.rs` (połączenie z wejściem recordera), `src/discovery.rs`
(ogłoszenia recorderów), `src/gui.rs` (okno), `src/config.rs`
(`~/.config/acompanion/config.json`).
