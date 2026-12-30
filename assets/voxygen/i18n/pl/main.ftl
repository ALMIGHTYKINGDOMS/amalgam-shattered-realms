main-username = Nazwa użytkownika
main-server = Serwer
main-password = Hasło
main-connecting = Łączenie
main-creating_world = Tworzenie świata
main-tip = Porada:
main-unbound_key_tip = nieprzypisany
main-notice =
    Welcome to the pre-alpha build of Amalgam: The Shattered Realms!

    Amalgam is a community rebrand built on the open-source Veloren project.

    Before you dive into the fun, please keep a few things in mind:

    - This is a very early build. Expect bugs, unfinished gameplay, unpolished mechanics, and missing features.

    - For feedback or bug reports about this rebrand, open an issue at https://github.com/ALMIGHTYKINGDOMS/amalgam-shattered-realms/issues. Please do not send Amalgam-specific reports to the upstream Veloren project.

    - Amalgam is based on Veloren, which is free software licensed under version 3 of the GNU General Public License. You are free to play, modify, and redistribute it under that license.

    - Upstream Veloren is a non-profit community project built by volunteers. This fork preserves the upstream credits and source-code history.

    - Online play uses Amalgam's own account service by default. Servers can also choose another compatible account service. See the multiplayer note below.

    Thanks for taking the time to read this notice. Have fun in the Shattered Realms!

    ~ The Amalgam maintainers
main-login_process =
    About multiplayer mode:

    Amalgam servers use Amalgam accounts. You need an account on the server's account service to play on servers with authentication enabled.

    The default Amalgam account service runs at http://localhost:8081. You can create an account at:
    http://localhost:8081/account/
main-login-server_not_found = Serwer nie został znaleziony
main-login-authentication_error = Błąd autoryzacji na serwerze
main-login-internal_error = Wewnętrzny błąd klienta (najprawdopodobniej postać gracza została usunięta)
main-login-failed_auth_server_url_invalid = Błąd w łączeniu się z serwerem kont
main-login-insecure_auth_scheme = Schemat autoryzacji HTTP NIE JEST wspierany. Jest niezabezpieczony! W celach programistycznych, jest dozwolony dla adresu 'localhost' oraz wersji deweloperskich.
main-login-server_full = Serwer jest pełny
main-login-untrusted_auth_server = Serwer autoryzacji nie jest zaufany
main-login-timeout = Przekroczenie czasu oczekiwania: serwer nie odpowiedział na czas (Przeciążenie lub problemy z połączeniem).
main-login-server_shut_down = Serwer został wyłączony
main-login-network_error = Błąd sieci
main-login-network_wrong_version = Serwer jest na innej wersji gry niż Ty, sprawdź czy są dostępne aktualizacje.
main-login-failed_sending_request = Błąd z wysysłaniem próby logowania
main-login-invalid_character = Wybrano nieprawidłową postać
main-login-client_crashed = Klient się wysypał
main-login-not_on_whitelist = Musisz poprosić o dopisanie na listę dozwolonych graczy
main-login-banned = Konto zostało zbanowane z powodu:
main-login-kicked = Sesja została zamknięta z powodu:
main-login-select_language = Wybierz język
main-login-client_version = Wersja klienta
main-login-server_version = Wersja serwera
main-login-client_init_failed = Błąd inicjalizacji klienta: { $init_fail_reason }
main-login-username_bad_characters = Nazwa użytkownika zawiera nieprawidłowe znaki! (Dozwolone są tylko: znaki alfanumeryczne, '_' i '-')
main-login-username_too_long = Nazwa użytkownika jest zbyt długa! Maksymalna długość: { $max_len }
main-servers-select_server = Wybierz serwer
main-servers-singleplayer_error = Błąd połączenia z serwerem wewnętrznym: { $sp_error }
main-servers-network_error = Błąd sieci: { $raw_error }
main-servers-participant_error = Uczestnik rozłączony/błąd protokołu: { $raw_error }
main-servers-stream_error = Błąd kompresji/połączenia/(de)serializacji klienta: { $raw_error }
main-servers-database_error = Błąd bazy danych serwera: { $raw_error }
main-servers-persistence_error = Błąd systemu przechowywania danych serwera (Prawdopodobnie związany z zasobami lub danymi postaci): { $raw_error }
main-servers-other_error = Ogólny błąd serwera: { $raw_error }
main-credits = Podziękowania
main-credits-created_by = utworzone przez
main-credits-music = Muzyka
main-credits-fonts = Czcionki
main-credits-other_art = Inna Sztuka
main-credits-contributors = Współtwórcy
loading-tips =
    .a0 = Naciśnij '{ $gameinput-togglelantern }' by zapalić latarnię.
    .a1 = Naciśnij '{ $gameinput-controls }' by zobaczyć podstawową klawiszologię.
    .a2 = Wpisz /say lub /s by rozmawiać tylko z pobliskimi graczami.
    .a3 = Wpisz /region lub /r by ograniczyć zasięg wiadomości do kilkuset bloków od Ciebie.
    .a4 = Administratorzy mogą używać komendy /build by wejść w tryb budowania.
    .a5 = Możesz użyć /group lub /g by rozmawiać z graczami w grupie.
    .a6 = Aby wysłać wiadomość prywatną, użyj /tell po czym dodaj nazwę docelowego gracza i wiadomość.
    .a7 = Rozglądaj się za jedzeniem, skrzyniami oraz skarbami - są one rozrzucone po całym świecie!
    .a8 = Ekwipunek zapełniony jedzeniem? Ugotuj z tego lepsze jedzenie!
    .a9 = Zastanawiasz się nad kolejnym wypadem? Spróbuj któryś z wielu lochów na mapie!
    .a10 = Nie zapomnij o dostosowaniu ustawień graficznych. Wciśnij '{ $gameinput-settings }' by otworzyć ustawienia.
    .a11 = Gra jest lepsza z innymi! Wciśnij '{ $gameinput-social }' by sprawdzić kto jest zalogowany.
    .a12 = Użyj '{ $gameinput-dance }' by zatańczyć :)
    .a13 = Użyj '{ $gameinput-glide }' by wyciągnąć lotnię! Spokojnie, nie jest lepiona woskiem.
    .a14 = Amalgam: The Shattered Realms is still in pre-alpha. We do our best to improve it every day!
    .a15 = Jeśli chcesz pomóc w rozwijaniu projektu, albo porozmawiać z nami - wpadnij na naszego Discorda [EN]
    .a16 = Możesz przełączać typ paska zdrowia w opcjach.
    .a17 = Usiądź obok ogniska (używając '{ $gameinput-sit }') by powoli wyleczyć się z obrażeń.
    .a18 = Potrzebujesz więcej slotów w ekwipunku, albo nowego uzbrojenia? Wciśnij '{ $gameinput-crafting }' aby otworzyć menu tworzenia!
    .a19 = Wciśnij '{ $gameinput-roll }' aby się przeturlać. Turlanie może zostać użyte do szybszego poruszania się lub unikania wrogich ataków.
    .a20 = Zastanawiasz się do czego służy dany przedmiot? Wyszukaj 'input:<item name>' w polu wytwarzania aby zobaczyć w jakich recepturach jest on wykorzystywany.
    .a21 = Znalazłeś coś fajnego? Zrób temu zdjęcie wciskając '{ $gameinput-screenshot }'.
main-singleplayer-delete = Usuń
main-singleplayer-world_name = Nazwa świata
main-singleplayer-random_seed = Losowo
