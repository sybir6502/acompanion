# Zasady projektu

- Rozmowa i dokumentacja po polsku; kod, komentarze i nazwy w kodzie po angielsku.
- Tylko Linux (Ubuntu), audio przez API JACK (w praktyce PipeWire). Bez cpal i bez Windows/macOS.
- acompanion to program dla muzyka (np. wokalisty) do sesji nagraniowej z `recorder`
  (https://github.com/sybir6502/recorder). Protokół i biblioteka sieciowa `netaudio` są
  w tamtym repozytorium (zależność z gita; opis: `docs/PROTOCOL.md` recordera). Zmiany
  protokołu robimy tam, a tu tylko podnosimy zależność.
- Interfejs ma być prosty: muzyk nie podaje adresów ani parametrów technicznych; program
  dobiera je sam (recorder znajduje przez ogłoszenia w sieci).

## Wątek audio (callback JACK i wszystko, co wywołuje)

- Zero alokacji, locków, I/O (także gniazd sieciowych), logowania i panik na danych
  wejściowych. W buildach debug globalny alokator `assert_no_alloc` przerywa program przy
  alokacji w callbacku.
- Komunikacja z resztą programu tylko przez kolejki `rtrb` i atomiki. Sieć obsługują
  osobne wątki z `netaudio`.

## Przed commitem

`cargo fmt`, `cargo clippy --all-targets`, `cargo test` bez błędów i ostrzeżeń.
