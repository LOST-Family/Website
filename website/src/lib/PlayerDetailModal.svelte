<script lang="ts">
    import { fade, scale, slide } from './bewegung';
    import Skelett from './Skelett.svelte';
    import { knopfArbeitet } from './knopf';
    import { quintOut } from 'svelte/easing';
    import type { GameType } from './auth';
    import {
        getArenaNum,
        getArenaImageUrl,
        hideOnError,
        badgeNameFromId,
    } from './crUtils';
    import { getClanBadgeUrl } from './clanDisplay';

    export let player: any;
    export let gameType: GameType;
    export let theme: 'dark' | 'light' = 'dark';
    export let isOpen: boolean = false;
    /** Details werden noch geholt: Kopf aus der Liste zeigen, Rest als Platzhalter. */
    export let laedt: boolean = false;
    export let onClose: () => void;
    export let otherAccounts: any[] = [];
    export let hasKickpointAccess: boolean = false;
    export let isAdmin: boolean = false;
    export let onNavigateToProfile: ((userId: string) => void) | null = null;
    export let onSelectOtherAccount: ((acc: any) => void) | null = null;
    /// Nur ein Vorfilter für die Oberfläche: Knöpfe zeigen statt den Nutzer in
    /// ein 403 laufen zu lassen. Die verbindliche Entscheidung trifft der Bot,
    /// und zwar gegen die echten Discord-Rollen in genau diesem Clan.
    export let canManageRoles: boolean = false;
    export let onChangeRole:
        | ((rolle: string) => Promise<{ ok: boolean; text: string }>)
        | null = null;

    // Die Rangnamen sind die des Bots, nicht die der Anzeige. „hiddencoleader"
    // ist kein Tippfehler: ein Vize ohne die Discord-Rolle, damit er die Rechte
    // hat, ohne in der Mitgliederliste als Vize aufzutauchen.
    const RANGE: Array<{ wert: string; anzeige: string; hinweis?: string }> = [
        { wert: 'leader', anzeige: 'Anführer' },
        { wert: 'coLeader', anzeige: 'Vize-Anführer' },
        {
            wert: 'hiddencoleader',
            anzeige: 'Vize (versteckt)',
            hinweis: 'Vize-Rechte, ohne die Discord-Rolle zu bekommen',
        },
        { wert: 'admin', anzeige: 'Ältester' },
        { wert: 'member', anzeige: 'Mitglied' },
    ];

    export let canManageKickpoints: boolean = false;
    export let kickpointReasons: Array<{ name: string; amount?: number }> = [];
    export let onKickpointAction:
        | ((
              aktion: 'add' | 'edit' | 'remove',
              koerper: Record<string, unknown>,
          ) => Promise<{ ok: boolean; text: string }>)
        | null = null;

    let rangLaeuft: string | null = null;
    let rangMeldung: { ok: boolean; text: string } | null = null;

    // --- Kickpunkte ---
    let kpGrund = '';
    let kpAnzahl = 1;
    let kpDatum = heuteAlsFeld();
    let kpFormularOffen = false;
    let kpLaeuft = false;
    let kpMeldung: { ok: boolean; text: string } | null = null;
    // Welcher bestehende Kickpunkt gerade bearbeitet wird (dessen id), und
    // welcher auf die Löschbestätigung wartet.
    let kpBearbeitet: number | null = null;
    let kpEntwurf = { reason: '', amount: 1, date: '' };
    let kpLoeschFrage: number | null = null;

    function heuteAlsFeld(): string {
        const d = new Date();
        return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
    }

    /// Der Bot erwartet dd.MM.yyyy, das Eingabefeld liefert yyyy-MM-dd.
    function feldZuBot(wert: string): string {
        const [j, m, t] = wert.split('-');
        return `${t}.${m}.${j}`;
    }

    /// Umgekehrt für das Bearbeiten: der Bot liefert einen Zeitstempel.
    function botZuFeld(wert: string | undefined): string {
        if (!wert) return heuteAlsFeld();
        const d = new Date(wert);
        if (Number.isNaN(d.getTime())) return heuteAlsFeld();
        return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
    }

    function grundGewaehlt(name: string) {
        kpGrund = name;
        // Die hinterlegte Punktzahl als Vorschlag übernehmen; ändern darf man
        // sie trotzdem, dafür ist das Feld daneben da.
        const r = kickpointReasons.find((x) => x.name === name);
        if (r && typeof r.amount === 'number') kpAnzahl = r.amount;
    }

    $: if (player) {
        kpFormularOffen = false;
        kpMeldung = null;
        kpBearbeitet = null;
        kpLoeschFrage = null;
        kpGrund = '';
        kpAnzahl = 1;
        kpDatum = heuteAlsFeld();
    }

    async function kpAusfuehren(
        aktion: 'add' | 'edit' | 'remove',
        koerper: Record<string, unknown>,
    ) {
        if (!onKickpointAction || kpLaeuft) return;
        const fertig = knopfArbeitet();
        kpLaeuft = true;
        kpMeldung = null;
        let ok = false;
        try {
            kpMeldung = await onKickpointAction(aktion, koerper);
            ok = kpMeldung.ok;
            if (kpMeldung.ok) {
                kpFormularOffen = false;
                kpBearbeitet = null;
                kpLoeschFrage = null;
                kpGrund = '';
                kpAnzahl = 1;
                kpDatum = heuteAlsFeld();
            }
        } catch (e: any) {
            kpMeldung = { ok: false, text: e?.message ?? 'Unbekannter Fehler' };
        } finally {
            kpLaeuft = false;
            await fertig(ok);
        }
    }

    // Beim Wechsel auf einen anderen Spieler die alte Meldung wegräumen, sonst
    // klebt sie am nächsten Namen.
    $: if (player) {
        rangMeldung = null;
        rangLaeuft = null;
    }

    async function rangSetzen(rolle: string) {
        if (!onChangeRole || rangLaeuft) return;
        rangLaeuft = rolle;
        rangMeldung = null;
        try {
            rangMeldung = await onChangeRole(rolle);
        } catch (e: any) {
            rangMeldung = { ok: false, text: e?.message ?? 'Unbekannter Fehler' };
        } finally {
            rangLaeuft = null;
        }
    }

    // Fokus beim Öffnen ins Fenster (Schließen-Knopf), beim Schließen zurück auf die Zeile,
    // von der es kam; Esc schließt auch, wenn der Fokus noch draußen war.
    function fokusHinein(knopf: HTMLElement) {
        const vorher = document.activeElement as HTMLElement | null;
        knopf.focus({ preventScroll: true });
        return {
            destroy() {
                if (vorher && document.contains(vorher)) vorher.focus({ preventScroll: true });
            },
        };
    }
    function fensterTaste(e: KeyboardEvent) {
        if (isOpen && player && e.key === 'Escape') onClose();
    }
</script>

<svelte:window on:keydown={fensterTaste} />

{#if isOpen && player}
    <div
        class="modal-backdrop"
        on:click|self={onClose}
        role="presentation"
        transition:fade={{ duration: 150 }}
    >
        <div
            class="modal-content"
            role="dialog"
            aria-modal="true"
            aria-labelledby="spieler-name"
            transition:scale={{
                duration: 200,
                opacity: 0,
                start: 0.98,
                easing: quintOut,
            }}
        >
            <button
                class="close-modal"
                use:fokusHinein
                on:click={onClose}
                aria-label="Schließen"
                title="Schließen"
            >
                <svg
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="3"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                >
                    <path d="M18 6L6 18" />
                    <path d="M6 6l12 12" />
                </svg>
            </button>

            <div class="modal-scroll-area">
                <div class="modal-header">
                    <div class="player-info-large">
                        {#if gameType === 'coc'}
                            <img
                                src={player.leagueTier?.iconUrls?.large ||
                                    player.league?.iconUrls?.large ||
                                    player.league?.iconUrls?.medium}
                                alt={player.leagueTier?.name ||
                                    player.league?.name}
                                class="league-icon-large"
                            />
                        {:else if gameType === 'bs' && player.icon?.id}
                            <img
                                src="https://cdn.brawlify.com/profile-icons/regular/{player
                                    .icon.id}.png"
                                alt=""
                                class="league-icon-large"
                                on:error={hideOnError}
                            />
                        {:else if player.arena}
                            <div class="arena-icon-container">
                                <img
                                    src={getArenaImageUrl(player.arena.id)}
                                    alt=""
                                    class="arena-img"
                                    on:error={hideOnError}
                                />
                                <span class="arena-fallback-label"
                                    >A{getArenaNum(player.arena.id)}</span
                                >
                            </div>
                        {/if}
                        <div class="player-titles">
                            <div class="title-with-link">
                                <h2 id="spieler-name">
                                    {player.nameDB || player.name}
                                </h2>
                                {#if player.userId && onNavigateToProfile && isAdmin}
                                    <button
                                        class="hm-link view-profile-btn"
                                        on:click={() =>
                                            onNavigateToProfile(player.userId)}
                                        title="Profil ansehen"
                                    >
                                        Profil ansehen
                                    </button>
                                {/if}
                            </div>
                            <p class="tag mono">{player.tag}</p>
                            {#if player.clan}
                                <div class="clan-info-small">
                                    {#if getClanBadgeUrl(player.clan)}
                                        <img
                                            src={getClanBadgeUrl(player.clan)}
                                            alt=""
                                        />
                                    {/if}
                                    <span>{player.clan.name}</span>
                                </div>
                            {/if}
                        </div>
                    </div>
                    <div class="th-display">
                        {#if gameType === 'coc'}
                            <span class="hm-gravur th-level">Rathaus {player.townHallLevel}</span>
                            {#if player.builderHallLevel}
                                <span class="bh-level">Meisterhütte {player.builderHallLevel}</span>
                            {/if}
                        {:else if gameType === 'bs'}
                            <span class="hm-gravur th-level">{player.rankedRankName || 'Ohne Rang'}</span>
                        {:else}
                            <span class="hm-gravur th-level">{player.arena?.name ||
                                    `Arena ${player.arena?.id || '?'}`}</span>
                        {/if}
                    </div>
                </div>

                <div class="modal-body">
                    {#if laedt}
                        <!-- Details kommen noch: Kopf steht schon aus der Mitgliederliste, darunter Platzhalter statt Schleier (Lauf ui-gefuehl) -->
                        <div class="laedt-platz"><Skelett art="text" anzahl={6} titel="Spielerdetails werden geladen" /></div>
                    {:else}
                    <div class="stats-grid-large">
                        {#if gameType === 'coc'}
                            <div class="stat-card">
                                <span class="label">EXP Level</span>
                                <span class="value">{player.expLevel}</span>
                            </div>
                            <div class="stat-card">
                                <span class="label">Kriegssterne</span>
                                <span class="value">{player.warStars || 0}</span
                                >
                            </div>
                            <div class="stat-card">
                                <span class="label">Spenden</span>
                                <span class="value"
                                    >{player.donations || 0}</span
                                >
                            </div>
                            <div class="stat-card">
                                <span class="label">Erhaltene Spenden</span>
                                <span class="value"
                                    >{player.donationsReceived || 0}</span
                                >
                            </div>
                        {:else if gameType === 'bs'}
                            <div class="stat-card">
                                <span class="label">Trophäen</span>
                                <span class="value"
                                    >{(player.trophies || 0).toLocaleString(
                                        'de-DE',
                                    )}</span
                                >
                            </div>
                            <div class="stat-card">
                                <span class="label">Bestwert</span>
                                <span class="value"
                                    >{(
                                        player.highestTrophies || 0
                                    ).toLocaleString('de-DE')}</span
                                >
                            </div>
                            <div class="stat-card">
                                <span class="label">Siege 3 gegen 3</span>
                                <span class="value"
                                    >{(
                                        player['3vs3Victories'] || 0
                                    ).toLocaleString('de-DE')}</span
                                >
                            </div>
                            <div class="stat-card">
                                <span class="label">Solo-Siege</span>
                                <span class="value"
                                    >{(player.soloVictories || 0).toLocaleString(
                                        'de-DE',
                                    )}</span
                                >
                            </div>
                            <div class="stat-card">
                                <span class="label">Duo-Siege</span>
                                <span class="value"
                                    >{(player.duoVictories || 0).toLocaleString(
                                        'de-DE',
                                    )}</span
                                >
                            </div>
                            <div class="stat-card">
                                <span class="label">EXP Level</span>
                                <span class="value">{player.expLevel || 0}</span
                                >
                            </div>
                        {:else}
                            <div class="stat-card">
                                <span class="label">EXP Level</span>
                                <span class="value">{player.expLevel}</span>
                            </div>
                            <div class="stat-card">
                                <span class="label">Siege gesamt</span>
                                <span class="value">{player.wins || 0}</span>
                            </div>
                            <div class="stat-card">
                                <span class="label">Spenden</span>
                                <span class="value"
                                    >{player.donations || 0}</span
                                >
                            </div>
                            <div class="stat-card">
                                <span class="label">Trophäen</span>
                                <span class="value">{player.trophies || 0}</span
                                >
                            </div>
                        {/if}
                    </div>
                    {#if hasKickpointAccess}
                        <div class="stats-grid-large kickpoints-stats">
                            <div class="stat-card">
                                <span class="label">Kickpunkte</span>
                                <span
                                    class="value {(player.activeKickpointsSum ||
                                        0) >= 10
                                        ? 'danger'
                                        : ''}"
                                >
                                    {player.activeKickpointsSum || 0}
                                </span>
                            </div>
                            <div class="stat-card">
                                <span class="label"
                                    >Kickpunkte gesamt</span
                                >
                                <span class="value">
                                    {player.totalKickpoints || 0}
                                </span>
                            </div>
                        </div>
                    {/if}

                    <!-- Other Accounts -->
                    {#if player.playerAccounts && player.playerAccounts.length > 1}
                        <div
                            class="detail-section"
                        >
                            <h3>Weitere verknüpfte Accounts</h3>
                            <div class="other-accounts-grid">
                                {#each player.playerAccounts as acc}
                                    {#if acc.tag !== player.tag}
                                        <button
                                            class="other-account-btn"
                                            on:click={() => {
                                                onClose();
                                                window.location.href = `/clash/player/${acc.tag.replace('#', '')}`;
                                            }}
                                        >
                                            <span class="acc-name"
                                                >{acc.name || acc.tag}</span
                                            >
                                            <span class="acc-tag"
                                                >{acc.tag}</span
                                            >
                                        </button>
                                    {/if}
                                {/each}
                            </div>
                        </div>
                    {/if}

                    <!-- Rang im Clan ändern. Vorerst nur Clash of Clans:
                         Clash Royale und Brawl Stars kennen andere Rangnamen,
                         und dieser Weg soll erst an einem Spiel stehen. -->
                    {#if canManageRoles && onChangeRole && gameType === 'coc' && player.tag}
                        <div
                            class="detail-section"
                        >
                            <h3>Rang im Clan</h3>
                            <div class="rang-knoepfe">
                                {#each RANGE as r}
                                    <button
                                        class="rang-knopf"
                                        class:aktuell={player.role === r.wert}
                                        disabled={rangLaeuft !== null ||
                                            player.role === r.wert}
                                        title={r.hinweis ?? ''}
                                        on:click={() => rangSetzen(r.wert)}
                                    >
                                        {#if rangLaeuft === r.wert}
                                            <span class="rang-spinner"></span>
                                        {:else if player.role === r.wert}
                                            <svg class="rang-haken" viewBox="0 0 16 16" aria-hidden="true"><path d="M3 8.5l3.2 3L13 4.5" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" /></svg>
                                        {/if}
                                        {r.anzeige}{#if player.role === r.wert}<span class="nur-vorleser"> (aktueller Rang)</span>{/if}
                                    </button>
                                {/each}
                            </div>
                            {#if rangMeldung}
                                <p
                                    class="rang-meldung"
                                    class:fehler={!rangMeldung.ok}
                                    transition:slide={{ duration: 200 }}
                                >
                                    {rangMeldung.text}
                                </p>
                            {/if}
                            <p class="rang-fusszeile">
                                Ob du das darfst, entscheidet der Bot anhand
                                deiner Discord-Rollen in diesem Clan. Jede
                                Änderung wird protokolliert.
                            </p>
                        </div>
                    {/if}

                    <!-- Kickpoints History -->
                    {#if hasKickpointAccess && ((player.kickpoints && player.kickpoints.length > 0) || (player.activeKickpoints && player.activeKickpoints.length > 0) || (canManageKickpoints && onKickpointAction && gameType === 'coc'))}
                        <div
                            class="detail-section"
                        >
                            <h3>Kickpunkte</h3>
                            <div class="kickpoints-list">
                                {#each player.kickpoints || player.activeKickpoints || [] as kp}
                                    <div class="kp-item">
                                        {#if kpBearbeitet === kp.id}
                                            <!-- Bearbeiten an Ort und Stelle -->
                                            <div class="kp-formular">
                                                <label class="kp-etikett">Grund
                                                    <input class="kp-feld" type="text" bind:value={kpEntwurf.reason} />
                                                </label>
                                                <label class="kp-etikett kp-schmal">Punkte
                                                    <input class="kp-feld" type="number" bind:value={kpEntwurf.amount} />
                                                </label>
                                                <label class="kp-etikett">Datum
                                                    <input class="kp-feld" type="date" bind:value={kpEntwurf.date} />
                                                </label>
                                                <button
                                                    class="kp-knopf kp-knopf-haupt"
                                                    disabled={kpLaeuft ||
                                                        !kpEntwurf.reason.trim()}
                                                    on:click={() =>
                                                        kpAusfuehren('edit', {
                                                            id: kp.id,
                                                            reason: kpEntwurf.reason.trim(),
                                                            amount: Number(kpEntwurf.amount),
                                                            date: feldZuBot(kpEntwurf.date),
                                                        })}>Speichern</button
                                                >
                                                <button
                                                    class="kp-knopf"
                                                    disabled={kpLaeuft}
                                                    on:click={() => (kpBearbeitet = null)}
                                                    >Abbrechen</button
                                                >
                                            </div>
                                        {:else}
                                            <div class="kp-header">
                                                <!-- Der Grund steht im Feld
                                                     description; ein reason
                                                     liefert die API nicht. -->
                                                <span class="kp-reason"
                                                    >{kp.description ??
                                                        kp.reason ??
                                                        'Ohne Grund'}</span
                                                >
                                                <span
                                                    class="kp-amount {kp.amount > 0
                                                        ? 'positive'
                                                        : 'negative'}"
                                                >
                                                    {kp.amount > 0
                                                        ? '+'
                                                        : ''}{kp.amount}
                                                </span>
                                            </div>
                                            <div class="kp-footer">
                                                <span class="kp-date"
                                                    >{new Date(
                                                        kp.date || kp.givenDate || kp.createdAt,
                                                    ).toLocaleDateString('de-DE')}</span
                                                >
                                                {#if kp.expirationDate}
                                                    <span class="kp-desc"
                                                        >verfällt {new Date(
                                                            kp.expirationDate,
                                                        ).toLocaleDateString('de-DE')}</span
                                                    >
                                                {/if}
                                                {#if canManageKickpoints && onKickpointAction && gameType === 'coc' && kp.id}
                                                    <span class="kp-aktionen">
                                                        {#if kpLoeschFrage === kp.id}
                                                            <!-- Frage nennt das Ding und die Folge, sicherer Weg zuerst, Aktion benannt (DESIGN.md Bestätigungen) -->
                                                            <span class="kp-frage">Kickpunkt <b>{kp.description ?? kp.reason ?? 'ohne Grund'}</b> löschen? Lässt sich nicht rückgängig machen.</span>
                                                            <button
                                                                class="kp-knopf"
                                                                disabled={kpLaeuft}
                                                                on:click={() =>
                                                                    (kpLoeschFrage = null)}
                                                                >Abbrechen</button
                                                            >
                                                            <button
                                                                class="kp-knopf kp-knopf-warnung"
                                                                disabled={kpLaeuft}
                                                                on:click={() =>
                                                                    kpAusfuehren('remove', {
                                                                        id: kp.id,
                                                                    })}
                                                                >Kickpunkt löschen</button
                                                            >
                                                        {:else}
                                                            <button
                                                                class="kp-knopf"
                                                                disabled={kpLaeuft}
                                                                on:click={() => {
                                                                    kpBearbeitet = kp.id;
                                                                    kpLoeschFrage = null;
                                                                    kpEntwurf = {
                                                                        reason:
                                                                            kp.description ??
                                                                            kp.reason ??
                                                                            '',
                                                                        amount: kp.amount,
                                                                        date: botZuFeld(
                                                                            kp.date ??
                                                                                kp.givenDate,
                                                                        ),
                                                                    };
                                                                }}>Ändern</button
                                                            >
                                                            <button
                                                                class="kp-knopf"
                                                                disabled={kpLaeuft}
                                                                on:click={() =>
                                                                    (kpLoeschFrage = kp.id)}
                                                                >Löschen</button
                                                            >
                                                        {/if}
                                                    </span>
                                                {/if}
                                            </div>
                                        {/if}
                                    </div>
                                {/each}
                            </div>

                            {#if canManageKickpoints && onKickpointAction && gameType === 'coc'}
                                {#if kpFormularOffen}
                                    <div class="kp-neu" transition:slide={{ duration: 200 }}>
                                        {#if kickpointReasons.length > 0}
                                            <div class="kp-gruende">
                                                {#each kickpointReasons as r}
                                                    <button
                                                        class="kp-grund"
                                                        class:gewaehlt={kpGrund === r.name}
                                                        disabled={kpLaeuft}
                                                        on:click={() => grundGewaehlt(r.name)}
                                                    >
                                                        {r.name}
                                                        {#if typeof r.amount === 'number'}
                                                            <span class="kp-grund-punkte"
                                                                >{r.amount}</span
                                                            >
                                                        {/if}
                                                    </button>
                                                {/each}
                                            </div>
                                        {/if}
                                        <div class="kp-formular">
                                            <label class="kp-etikett">Grund
                                                <input class="kp-feld" type="text" bind:value={kpGrund} placeholder="z. B. Angriff vergessen" />
                                            </label>
                                            <label class="kp-etikett kp-schmal">Punkte
                                                <input class="kp-feld" type="number" bind:value={kpAnzahl} />
                                            </label>
                                            <label class="kp-etikett">Datum
                                                <input class="kp-feld" type="date" bind:value={kpDatum} />
                                            </label>
                                            <button
                                                class="kp-knopf kp-knopf-haupt"
                                                disabled={kpLaeuft || !kpGrund.trim()}
                                                on:click={() =>
                                                    kpAusfuehren('add', {
                                                        reason: kpGrund.trim(),
                                                        amount: Number(kpAnzahl),
                                                        date: feldZuBot(kpDatum),
                                                    })}>Kickpunkt eintragen</button
                                            >
                                            <button
                                                class="kp-knopf"
                                                disabled={kpLaeuft}
                                                on:click={() => (kpFormularOffen = false)}
                                                >Abbrechen</button
                                            >
                                        </div>
                                        {#if !kpGrund.trim()}
                                            <p class="kp-fehlt">Zum Eintragen fehlt noch ein Grund: oben einen wählen oder selbst schreiben.</p>
                                        {/if}
                                    </div>
                                {:else}
                                    <button
                                        class="kp-knopf kp-knopf-haupt kp-oeffnen"
                                        on:click={() => {
                                            kpFormularOffen = true;
                                            kpMeldung = null;
                                        }}>Kickpunkt geben</button
                                    >
                                {/if}

                                {#if kpMeldung}
                                    <p
                                        class="rang-meldung"
                                        class:fehler={!kpMeldung.ok}
                                        transition:slide={{ duration: 200 }}
                                    >
                                        {kpMeldung.text}
                                    </p>
                                {/if}
                            {/if}
                        </div>
                    {/if}

                    {#if gameType === 'cr' && player.currentDeck}
                        <div class="detail-section">
                            <h3>Aktuelles Deck</h3>
                            <div class="deck-grid">
                                {#each player.currentDeck as card}
                                    <div class="card-item" title={card.name}>
                                        <img
                                            src={card.iconUrls?.medium}
                                            alt={card.name}
                                        />
                                        <span class="card-level"
                                            >LVL {card.level +
                                                (card.rarity === 'legendary'
                                                    ? 8
                                                    : card.rarity === 'epic'
                                                      ? 5
                                                      : card.rarity === 'rare'
                                                        ? 2
                                                        : 0)}</span
                                        >
                                    </div>
                                {/each}
                            </div>
                        </div>
                    {/if}

                    {#if gameType === 'cr' && player.badges && player.badges.length > 0}
                        <div class="detail-section">
                            <h3>Abzeichen</h3>
                            <div class="badges-grid-cr">
                                {#each player.badges as badge}
                                    <div
                                        class="badge-item-cr"
                                        title={badge.name}
                                    >
                                        <img
                                            src={badge.iconUrls?.large}
                                            alt={badge.name}
                                        />
                                    </div>
                                {/each}
                            </div>
                        </div>
                    {/if}

                    <!-- Heroes -->
                    {#if player.heroes && player.heroes.length > 0}
                        <div class="detail-section">
                            <h3>Helden</h3>
                            <div class="items-grid">
                                {#each player.heroes as hero}
                                    <div
                                        class="item-badge"
                                        class:maxed={hero.level ===
                                            hero.maxLevel}
                                        title={hero.name}
                                    >
                                        <span class="item-name"
                                            >{hero.name}</span
                                        >
                                        <span class="item-level"
                                            >{hero.level} / {hero.maxLevel}</span
                                        >
                                        <div class="progress-track">
                                            <div
                                                class="progress-bar"
                                                style:width="{(hero.level / hero.maxLevel) * 100}%"
                                            ></div>
                                        </div>
                                    </div>
                                {/each}
                            </div>
                        </div>
                    {/if}

                    <!-- Hero Equipment -->
                    {#if player.heroEquipment && player.heroEquipment.length > 0}
                        <div class="detail-section">
                            <h3>Helden-Ausrüstung</h3>
                            <div class="items-grid">
                                {#each player.heroEquipment as eq}
                                    <div
                                        class="item-badge"
                                        class:maxed={eq.level === eq.maxLevel}
                                        title={eq.name}
                                    >
                                        <span class="item-name">{eq.name}</span>
                                        <span class="item-level"
                                            >{eq.level} / {eq.maxLevel}</span
                                        >
                                        <div class="progress-track">
                                            <div
                                                class="progress-bar"
                                                style:width="{(eq.level / eq.maxLevel) * 100}%"
                                            ></div>
                                        </div>
                                    </div>
                                {/each}
                            </div>
                        </div>
                    {/if}

                    {#if player.labels && player.labels.length > 0}
                        <div class="detail-section">
                            <h3>Labels</h3>
                            <div class="labels-list">
                                {#each player.labels as label}
                                    <div class="label-badge">
                                        {#if label.iconUrls?.small}
                                            <img
                                                src={label.iconUrls.small}
                                                alt={label.name}
                                            />
                                        {/if}
                                        <span>{label.name}</span>
                                    </div>
                                {/each}
                            </div>
                        </div>
                    {/if}

                    <!-- Troops -->
                    {#if player.troops && player.troops.length > 0}
                        <div class="detail-section">
                            <h3>Truppen</h3>
                            <div class="items-grid">
                                {#each player.troops.filter((t: any) => !t.name.startsWith('Super ') && !['Sneaky Goblin', 'Rocket Balloon', 'Inferno Dragon', 'Ice Hound'].includes(t.name)) as troop}
                                    <div
                                        class="item-badge"
                                        class:maxed={troop.level ===
                                            troop.maxLevel}
                                        title={troop.name}
                                    >
                                        <span class="item-name"
                                            >{troop.name}</span
                                        >
                                        <span class="item-level"
                                            >{troop.level} / {troop.maxLevel}</span
                                        >
                                        <div class="progress-track">
                                            <div
                                                class="progress-bar"
                                                style:width="{(troop.level / troop.maxLevel) * 100}%"
                                            ></div>
                                        </div>
                                    </div>
                                {/each}
                            </div>
                        </div>
                    {/if}

                    <!-- Spells -->
                    {#if player.spells && player.spells.length > 0}
                        <div class="detail-section">
                            <h3>Zauber</h3>
                            <div class="items-grid">
                                {#each player.spells as spell}
                                    <div
                                        class="item-badge"
                                        class:maxed={spell.level ===
                                            spell.maxLevel}
                                        title={spell.name}
                                    >
                                        <span class="item-name"
                                            >{spell.name}</span
                                        >
                                        <span class="item-level"
                                            >{spell.level} / {spell.maxLevel}</span
                                        >
                                        <div class="progress-track">
                                            <div
                                                class="progress-bar"
                                                style:width="{(spell.level / spell.maxLevel) * 100}%"
                                            ></div>
                                        </div>
                                    </div>
                                {/each}
                            </div>
                        </div>
                    {/if}

                    {#if otherAccounts && otherAccounts.length > 0}
                        <div class="detail-section">
                            <h3>Weitere Accounts</h3>
                            <div class="other-accounts-list">
                                {#each otherAccounts as acc}
                                    <button
                                        class="other-acc-card"
                                        on:click={() =>
                                            onSelectOtherAccount?.(acc)}
                                    >
                                        {#if acc.clan?.badgeUrls?.small}
                                            <img
                                                src={acc.clan?.badgeUrls
                                                    ?.small || ''}
                                                alt=""
                                                class="acc-badge"
                                            />
                                        {/if}
                                        <div class="acc-info">
                                            <div class="acc-name">
                                                {acc.nameDB || acc.name}
                                            </div>
                                            <div class="acc-tag">{acc.tag}</div>
                                        </div>
                                    </button>
                                {/each}
                            </div>
                        </div>
                    {/if}
                    {/if}
                </div>
            </div>
        </div>
    </div>
{/if}

<style>
    /* Spielerfenster im Vereinsheim (Lauf vereinsheim-rest/clans, 21.12.2026): eine ruhige Holzfläche
       über abgedunkeltem Raum, Kanten und Schatten wie die Tafeln, Messing nur auf Antippbarem.
       Drei Größen: Name, Abschnitt/Zahl, Text. Zahlen tabellarisch in Vollkorn, Mono nur für Tags. */
    .laedt-platz {
        /* ungefähr die Höhe der Kennzahlen, damit das Fenster beim Eintreffen nicht stark wächst */
        min-height: 240px;
        padding: 8px 0;
    }
    .modal-backdrop {
        --warn: #f0a490;
        position: fixed;
        inset: 0;
        background: rgb(12 9 6 / 0.78);
        display: flex;
        align-items: center;
        justify-content: center;
        z-index: 2000;
        padding: 24px;
    }
    .modal-content {
        background: var(--holz-tafel);
        border-radius: var(--radius);
        box-shadow:
            inset 0 0 0 1px var(--gold-linie),
            0 2px 4px rgb(10 7 4 / 0.4),
            0 24px 64px rgb(10 7 4 / 0.55);
        width: 100%;
        max-width: 760px;
        max-height: calc(100dvh - 48px);
        position: relative;
        display: flex;
        flex-direction: column;
        overflow: hidden;
    }
    .modal-scroll-area {
        overflow-y: auto;
        flex-grow: 1;
        scrollbar-width: thin;
        scrollbar-color: rgb(242 233 216 / 0.2) transparent;
    }
    .close-modal {
        position: absolute;
        top: 12px;
        right: 12px;
        z-index: 2;
        width: 44px;
        height: 44px;
        display: flex;
        align-items: center;
        justify-content: center;
        border-radius: 999px;
        color: var(--akzent);
        background: var(--holz-tafel);
    }
    .close-modal:hover {
        color: var(--akzent-hell);
        background: rgb(242 233 216 / 0.06);
    }
    .close-modal svg {
        width: 20px;
        height: 20px;
    }

    .modal-header {
        display: flex;
        justify-content: space-between;
        align-items: center;
        gap: 24px;
        padding: 32px 72px 24px 32px;
        border-bottom: 1px solid var(--linie);
    }
    .player-info-large {
        display: flex;
        align-items: center;
        gap: 20px;
        min-width: 0;
    }
    .league-icon-large {
        width: 72px;
        height: 72px;
        object-fit: contain;
        flex: none;
    }
    .player-titles {
        min-width: 0;
    }
    .player-titles h2 {
        font-size: 2.25rem;
        font-weight: 700;
        letter-spacing: -0.02em;
        line-height: 1.05;
        overflow-wrap: anywhere;
    }
    .title-with-link {
        display: flex;
        align-items: baseline;
        gap: 4px 16px;
        flex-wrap: wrap;
    }
    .player-titles .tag {
        color: var(--leise);
        margin-top: 6px;
    }
    .clan-info-small {
        display: flex;
        align-items: center;
        gap: 8px;
        margin-top: 8px;
        font-size: var(--h-s);
    }
    .clan-info-small img {
        width: 24px;
        height: 24px;
        object-fit: contain;
    }
    .th-display {
        display: flex;
        flex-direction: column;
        align-items: flex-end;
        gap: 6px;
        flex: none;
        text-align: right;
    }
    .th-level {
        font-weight: 700;
    }
    .bh-level {
        color: var(--leise);
        font-size: var(--h-s);
    }

    .modal-body {
        padding: 8px 32px 32px;
    }
    .stats-grid-large {
        display: grid;
        grid-template-columns: repeat(4, minmax(0, 1fr));
        gap: 16px 24px;
        padding: 24px 0;
        border-bottom: 1px solid var(--linie);
    }
    .stat-card {
        display: flex;
        flex-direction: column-reverse;
        min-width: 0;
    }
    .stat-card .value {
        font-size: var(--h-m);
        font-weight: 700;
        line-height: 1.2;
        font-variant-numeric: tabular-nums;
    }
    .stat-card .value.danger {
        color: var(--warn);
    }
    .stat-card .label {
        font-size: var(--h-s);
        color: var(--leise);
    }

    .detail-section {
        padding: 24px 0;
        border-bottom: 1px solid var(--linie);
    }
    .detail-section:last-child {
        border-bottom: 0;
        padding-bottom: 0;
    }
    .detail-section h3 {
        font-size: var(--h-m);
        font-weight: 700;
        line-height: 1.2;
        margin-bottom: 16px;
    }

    /* Rang: Pillen wie die übrigen Knöpfe; der aktuelle ist gefüllt, fett und trägt einen Haken */
    .rang-knoepfe {
        display: flex;
        flex-wrap: wrap;
        gap: 8px;
    }
    .rang-knopf {
        display: inline-flex;
        align-items: center;
        gap: 8px;
        min-height: 44px;
        padding: 0 18px;
        border-radius: 999px;
        box-shadow: inset 0 0 0 1px var(--rahmen);
        color: var(--akzent);
        font-size: var(--h-s);
        font-weight: 700;
        white-space: nowrap;
        transition: transform 100ms var(--ease);
    }
    .rang-knopf:hover:not(:disabled) {
        background: rgb(242 233 216 / 0.06);
        color: var(--akzent-hell);
    }
    .rang-knopf:active:not(:disabled) {
        transform: scale(0.97);
    }
    .rang-knopf:disabled {
        cursor: default;
        color: var(--leise);
    }
    .rang-knopf.aktuell {
        color: var(--text);
        background: rgb(242 233 216 / 0.1);
        box-shadow: inset 0 0 0 1px rgb(242 233 216 / 0.6);
    }
    .rang-haken {
        width: 16px;
        height: 16px;
    }
    .rang-spinner {
        width: 12px;
        height: 12px;
        border: 2px solid var(--linie);
        border-top-color: var(--akzent);
        border-radius: 50%;
        animation: rang-dreht 0.8s linear infinite;
    }
    @keyframes rang-dreht {
        to {
            transform: rotate(360deg);
        }
    }
    .rang-meldung {
        margin-top: 12px;
        font-size: var(--h-s);
        color: var(--text);
    }
    .rang-meldung.fehler {
        color: var(--warn);
    }
    .rang-fusszeile {
        margin-top: 12px;
        font-size: var(--h-s);
        color: var(--leise);
        max-width: 60ch;
    }

    /* Kickpunkte */
    .kickpoints-list {
        border-top: 1px solid var(--linie);
        margin-bottom: 16px;
    }
    .kickpoints-list:empty {
        display: none;
    }
    .kp-item {
        padding: 12px 0;
        border-bottom: 1px solid var(--linie);
    }
    .kp-header {
        display: flex;
        justify-content: space-between;
        gap: 16px;
    }
    .kp-reason {
        font-weight: 700;
    }
    .kp-amount {
        font-weight: 700;
        font-variant-numeric: tabular-nums;
    }
    .kp-amount.positive {
        color: var(--warn);
    }
    .kp-footer {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 4px 16px;
        margin-top: 4px;
        font-size: var(--h-s);
        color: var(--leise);
        font-variant-numeric: tabular-nums;
    }
    .kp-aktionen {
        margin-left: auto;
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        justify-content: flex-end;
        gap: 8px;
    }
    .kp-frage {
        flex: 1 1 100%;
        color: var(--text);
    }
    .kp-knopf {
        min-height: 44px;
        padding: 0 16px;
        border-radius: 999px;
        box-shadow: inset 0 0 0 1px var(--rahmen);
        color: var(--text);
        font-size: var(--h-s);
        font-weight: 700;
        white-space: nowrap;
        transition: transform 100ms var(--ease);
    }
    .kp-knopf:hover:not(:disabled) {
        background: rgb(242 233 216 / 0.06);
    }
    .kp-knopf:active:not(:disabled) {
        transform: scale(0.97);
    }
    .kp-knopf:disabled {
        opacity: 0.5;
        cursor: default;
    }
    .kp-knopf-haupt {
        background: var(--akzent);
        color: var(--bg);
        box-shadow: none;
    }
    .kp-knopf-haupt:hover:not(:disabled) {
        background: var(--akzent-hell);
    }
    .kp-knopf-warnung {
        box-shadow: inset 0 0 0 1px var(--warn);
        color: var(--warn);
    }
    .kp-neu {
        margin-top: 16px;
    }
    .kp-gruende {
        display: flex;
        flex-wrap: wrap;
        gap: 8px;
        margin-bottom: 16px;
    }
    .kp-grund {
        min-height: 44px;
        padding: 0 16px;
        border-radius: 999px;
        box-shadow: inset 0 0 0 1px var(--rahmen);
        color: var(--akzent);
        font-size: var(--h-s);
        display: inline-flex;
        align-items: center;
        gap: 8px;
    }
    .kp-grund:hover:not(:disabled) {
        background: rgb(242 233 216 / 0.06);
    }
    .kp-grund.gewaehlt {
        color: var(--text);
        font-weight: 700;
        background: rgb(242 233 216 / 0.1);
        box-shadow: inset 0 0 0 1px rgb(242 233 216 / 0.6);
    }
    .kp-grund-punkte {
        color: var(--leise);
        font-variant-numeric: tabular-nums;
    }
    .kp-formular {
        display: flex;
        flex-wrap: wrap;
        gap: 12px;
        align-items: end;
    }
    .kp-etikett {
        display: grid;
        gap: 4px;
        flex: 1 1 160px;
        min-width: 0;
        font-size: var(--h-s);
        color: var(--leise);
    }
    .kp-etikett.kp-schmal {
        flex: 0 0 88px;
    }
    .kp-feld {
        min-height: 44px;
        padding: 0 12px;
        border: 0;
        border-radius: var(--radius);
        background: var(--bg);
        box-shadow: inset 0 0 0 1px var(--rahmen);
        color: var(--text);
        font: inherit;
        font-size: var(--h-s);
        width: 100%;
        min-width: 0;
        color-scheme: dark;
    }
    .kp-feld:focus-visible {
        outline: 2px solid var(--akzent);
        outline-offset: 2px;
    }
    .kp-fehlt {
        margin-top: 8px;
        font-size: var(--h-s);
        color: var(--leise);
    }

    /* Weitere Accounts */
    .other-accounts-grid,
    .other-accounts-list {
        border-top: 1px solid var(--linie);
    }
    .other-account-btn,
    .other-acc-card {
        display: flex;
        align-items: center;
        gap: 12px;
        width: 100%;
        min-height: 52px;
        padding: 8px 0;
        text-align: left;
        border-bottom: 1px solid var(--linie);
    }
    .other-account-btn .acc-name,
    .other-acc-card .acc-name {
        color: var(--akzent);
    }
    .other-account-btn:hover .acc-name,
    .other-acc-card:hover .acc-name {
        color: var(--akzent-hell);
        text-decoration: underline;
        text-underline-offset: 4px;
    }
    .acc-badge {
        width: 28px;
        height: 28px;
        object-fit: contain;
    }
    .acc-name {
        font-weight: 700;
    }
    .acc-tag {
        font-family: Mono, monospace;
        font-size: 0.8125rem;
        color: var(--leise);
    }
    .other-account-btn {
        justify-content: space-between;
    }

    /* Truppen, Helden, Zauber: dichtes Raster mit dünnem Balken; Volles fett */
    .items-grid {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(168px, 1fr));
        gap: 12px 24px;
    }
    .item-badge {
        display: grid;
        grid-template-columns: minmax(0, 1fr) auto;
        gap: 4px 8px;
        font-size: var(--h-s);
    }
    .item-name {
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }
    .item-level {
        color: var(--leise);
        font-variant-numeric: tabular-nums;
    }
    .item-badge.maxed .item-level {
        color: var(--text);
        font-weight: 700;
    }
    .progress-track {
        grid-column: 1 / -1;
        height: 3px;
        border-radius: 2px;
        background: rgb(242 233 216 / 0.1);
        overflow: hidden;
    }
    .progress-bar {
        height: 100%;
        background: #8a7a62;
    }
    .item-badge.maxed .progress-bar {
        background: var(--text);
    }

    /* Clash Royale / Brawl Stars */
    .arena-icon-container {
        width: 72px;
        height: 72px;
        display: flex;
        align-items: center;
        justify-content: center;
        position: relative;
        flex: none;
    }
    .arena-img {
        width: 72px;
        height: 72px;
        object-fit: contain;
    }
    .arena-fallback-label {
        position: absolute;
        color: var(--leise);
        font-variant-numeric: tabular-nums;
    }
    .deck-grid {
        display: grid;
        grid-template-columns: repeat(4, 1fr);
        gap: 16px;
    }
    .card-item {
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 8px;
    }
    .card-item img {
        width: 100%;
        height: auto;
    }
    .card-level {
        font-size: var(--h-s);
        color: var(--leise);
        font-variant-numeric: tabular-nums;
    }
    .badges-grid-cr,
    .labels-list {
        display: flex;
        flex-wrap: wrap;
        gap: 12px 20px;
    }
    .badge-item-cr img {
        width: 48px;
        height: 48px;
        object-fit: contain;
    }
    .label-badge {
        display: inline-flex;
        align-items: center;
        gap: 8px;
        font-size: var(--h-s);
    }
    .label-badge img {
        width: 24px;
        height: 24px;
    }

    @media (max-width: 768px) {
        .modal-backdrop {
            padding: 0;
            align-items: flex-end;
        }
        .modal-content {
            max-width: none;
            max-height: 94dvh;
            border-radius: var(--radius) var(--radius) 0 0;
        }
        .modal-header {
            padding: 24px 64px 20px 20px;
            flex-direction: column;
            align-items: flex-start;
            gap: 12px;
        }
        .player-titles h2 {
            font-size: 1.75rem;
        }
        .th-display {
            flex-direction: row;
            align-items: center;
            gap: 16px;
        }
        .modal-body {
            padding: 4px 20px 32px;
        }
        .stats-grid-large {
            grid-template-columns: repeat(2, minmax(0, 1fr));
        }
        .league-icon-large,
        .arena-icon-container,
        .arena-img {
            width: 56px;
            height: 56px;
        }
        .deck-grid {
            grid-template-columns: repeat(4, 1fr);
            gap: 8px;
        }
    }
    @media (prefers-reduced-motion: reduce) {
        .rang-knopf,
        .kp-knopf {
            transition: none;
        }
    }
</style>
