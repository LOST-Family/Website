<script lang="ts">
    import { onMount } from 'svelte';
    import { user, loading, fetchUser, getApiPrefix } from './auth';
    import PlayerDetailModal from './PlayerDetailModal.svelte';
    import Skelett from './Skelett.svelte';
    import type { GameType } from './auth';
    import { getClanBadgeUrl } from './clanDisplay';
    import './heim/arbeit.css';

    export let theme: 'dark' | 'light' = 'dark';
    export let apiBaseUrl: string = '';
    export let viewUserId: string | null = null;

    let cocPlayerAccounts: any[] = [];
    let crPlayerAccounts: any[] = [];
    let bsPlayerAccounts: any[] = [];
    let accountsLoading = false;
    let accountsError: string | null = null;
    let userError: string | null = null;
    let selectedPlayer: any = null;
    let selectedGameType: GameType = 'coc';
    let hasInitialFetched = false;
    let viewedUser: any = null;

    async function fetchViewedUser() {
        if (!viewUserId) return;
        userError = null;
        try {
            const response = await fetch(
                `${apiBaseUrl}/api/users/${viewUserId}`,
                {
                    credentials: 'include',
                },
            );
            if (response.ok) {
                viewedUser = await response.json();
            } else {
                userError = 'Benutzer konnte nicht geladen werden';
            }
        } catch (error) {
            console.error('Failed to fetch viewed user:', error);
            userError = 'Netzwerkfehler beim Laden des Profils';
        }
    }

    async function fetchPlayerAccounts() {
        if (accountsLoading) return;
        accountsLoading = true;
        hasInitialFetched = true;
        accountsError = null;
        try {
            const url = viewUserId
                ? `${apiBaseUrl}/api/users/${viewUserId}/accounts`
                : `${apiBaseUrl}/api/me/accounts`;

            const response = await fetch(url, {
                credentials: 'include',
            });
            if (response.ok) {
                const data = await response.json();
                // Backend now returns { coc: [...], cr: [...], bs: [...] }
                if (data && typeof data === 'object' && !Array.isArray(data)) {
                    cocPlayerAccounts = data.coc || [];
                    crPlayerAccounts = data.cr || [];
                    bsPlayerAccounts = data.bs || [];
                } else {
                    // Fallback for old format (array = CoC accounts)
                    cocPlayerAccounts = Array.isArray(data) ? data : [];
                    crPlayerAccounts = [];
                    bsPlayerAccounts = [];
                }

                // If viewing own accounts, refresh global user state to get updated linked_players
                if (!viewUserId) {
                    fetchUser();
                }
            } else {
                accountsError = 'Fehler beim Laden der Accounts';
            }
        } catch (error) {
            console.error('Failed to fetch player accounts:', error);
            accountsError = 'Netzwerkfehler beim Laden der Accounts';
        } finally {
            accountsLoading = false;
        }
    }

    async function openPlayerModal(player: any, gameType: GameType) {
        selectedPlayer = player;
        selectedGameType = gameType;
        document.body.style.overflow = 'hidden';

        try {
            const encodedTag = encodeURIComponent(player.tag);
            const apiPrefix = getApiPrefix(gameType);

            // Fetch identity and kickpoints in parallel for ALL games
            const [kpRes, idRes] = await Promise.all([
                fetch(
                    `${apiBaseUrl}${apiPrefix}/players/${encodedTag}/kickpoints/details`,
                    { credentials: 'include' },
                ),
                fetch(
                    `${apiBaseUrl}${apiPrefix}/players/${encodedTag}/identity`,
                    { credentials: 'include' },
                ),
            ]);

            let kickpoints = [];
            if (kpRes.ok) kickpoints = await kpRes.json();

            let identity = {};
            if (idRes.ok) identity = await idRes.json();

            if (selectedPlayer && selectedPlayer.tag === player.tag) {
                selectedPlayer = {
                    ...selectedPlayer,
                    ...identity,
                    activeKickpoints: kickpoints,
                };
            }
        } catch (error) {
            console.error('Failed to fetch player details:', error);
        }
    }

    function closePlayerModal() {
        selectedPlayer = null;
        document.body.style.overflow = '';
    }

    $: displayUser = viewedUser || ($user && !viewUserId ? $user : null);
    $: isViewingOthers = viewUserId && $user && viewUserId !== $user.discord_id;

    onMount(() => {
        if ($user || viewUserId) {
            if (viewUserId) fetchViewedUser();
            fetchPlayerAccounts();
        }

        return () => {
            document.body.style.overflow = '';
        };
    });

    let lastId = viewUserId;
    $: if (viewUserId !== lastId) {
        lastId = viewUserId;
        hasInitialFetched = false;
        if (viewUserId) fetchViewedUser();
        else viewedUser = null;
        fetchPlayerAccounts();
    }

    $: if (
        ($user || viewUserId) &&
        !accountsLoading &&
        !hasInitialFetched &&
        !accountsError &&
        !userError
    ) {
        if (viewUserId) fetchViewedUser();
        fetchPlayerAccounts();
    }

    type Kennzahl = { label: string; wert: string; gefahr?: boolean };

    // Supercell liefert Rollen mal englisch klein (leader), mal als Konstante (ELDER) – auf Deutsch anzeigen
    const ROLLEN: Record<string, string> = {
        leader: 'Anführer',
        coleader: 'Vize-Anführer',
        co_leader: 'Vize-Anführer',
        admin: 'Ältester',
        elder: 'Ältester',
        member: 'Mitglied',
    };
    function rollenName(r: string): string {
        return ROLLEN[r.toLowerCase()] ?? r;
    }

    // Wie viele Accounts kommen? Fürs eigene Profil weiß das die Anmeldung schon (linked_*), dann hat der
    // Platzhalter genau so viele Zeilen wie die echte Liste und unten springt nichts. Fremde Profile: zwei.
    function erwartet(game: GameType): number {
        if (viewUserId || !$user) return 2;
        const l =
            game === 'coc'
                ? $user.linked_players
                : game === 'cr'
                  ? $user.linked_cr_players
                  : $user.linked_bs_players;
        return Array.isArray(l) ? l.length : 2;
    }
    const KENNZAHL_ZAHL: Record<GameType, number> = { coc: 3, cr: 5, bs: 3 };

    function zusammenfassung(coc: number, cr: number, bs: number): string {
        const teile: string[] = [];
        const n = (z: number, spiel: string) =>
            `${z === 0 ? 'keiner' : z} in ${spiel}`;
        teile.push(n(coc, 'Clash of Clans'));
        teile.push(n(cr, 'Clash Royale'));
        teile.push(n(bs, 'Brawl Stars'));
        return teile.join(', ');
    }

    const spiele: { key: GameType; titel: string; leer: string }[] = [
        { key: 'coc', titel: 'Clash of Clans', leer: 'Clash-of-Clans-Accounts' },
        { key: 'cr', titel: 'Clash Royale', leer: 'Clash-Royale-Accounts' },
        { key: 'bs', titel: 'Brawl Stars', leer: 'Brawl-Stars-Accounts' },
    ];

    function accountsVon(game: GameType, coc: any[], cr: any[], bs: any[]) {
        return game === 'coc' ? coc : game === 'cr' ? cr : bs;
    }

    function kickpunkte(player: any): Kennzahl {
        const aktiv = player.activeKickpointsSum || 0;
        const max = player.clanDB?.maxKickpoints;
        return {
            label: 'Kickpunkte',
            wert: `${aktiv} / ${max || '–'}`,
            gefahr: aktiv >= (max || 9),
        };
    }

    function zahl(n: any) {
        return (n || 0).toLocaleString('de-DE');
    }

    function kennzahlen(player: any, game: GameType): Kennzahl[] {
        if (game === 'coc') {
            return [
                { label: 'Rathaus', wert: String(player.townHallLevel ?? '–') },
                kickpunkte(player),
                { label: 'Kickpunkte gesamt', wert: String(player.totalKickpoints ?? 0) },
            ];
        }
        if (game === 'cr') {
            return [
                { label: 'Level', wert: String(player.expLevel || '–') },
                kickpunkte(player),
                { label: 'Kickpunkte gesamt', wert: String(player.totalKickpoints || 0) },
                { label: 'Trophäen', wert: player.trophies ? zahl(player.trophies) : '–' },
                { label: 'Bestwert', wert: player.bestTrophies ? zahl(player.bestTrophies) : '–' },
            ];
        }
        return [
            kickpunkte(player),
            { label: 'Trophäen', wert: zahl(player.trophies) },
            { label: 'Bestwert', wert: zahl(player.highestTrophies) },
        ];
    }

    function rolleVon(player: any, game: GameType): string | null {
        if (game === 'coc')
            return player.roleInClan && player.roleInClan !== 'NOTINCLAN' ? player.roleInClan : null;
        if (game === 'cr') return player.role && player.role !== 'notMember' ? player.role : null;
        return null;
    }

    function iconVon(player: any, game: GameType): string | null {
        if (game === 'coc')
            return player.leagueTier?.iconUrls?.large || player.league?.iconUrls?.large || null;
        if (game === 'bs' && player.icon?.id)
            return `https://cdn.brawlify.com/profile-icons/regular/${player.icon.id}.png`;
        return null;
    }

    function iconText(player: any, game: GameType): string {
        if (game === 'coc') return player.leagueTier?.name || player.league?.name || '';
        return '';
    }

    // Clanzeilen je Spiel: [Etikett, Wappen-Objekt, Name]
    function clans(player: any, game: GameType) {
        if (game === 'coc')
            return [
                { label: 'Clan', obj: player.clanDB, name: player.clanDB?.nameDB || 'Kein Clan' },
                { label: 'Aktuell', obj: player.clan, name: player.clan?.name || 'Kein Clan' },
            ];
        if (game === 'cr')
            return [{ label: 'Clan', obj: player.clan, name: player.clan?.name || 'Kein Clan' }];
        return [{ label: 'Club', obj: null, name: player.club?.name || 'Kein Club' }];
    }

    function oeffnen(e: KeyboardEvent, player: any, game: GameType) {
        if (e.key === 'Enter' || e.key === ' ') {
            e.preventDefault();
            openPlayerModal(player, game);
        }
    }
</script>

<div class="hm-seite ar-flaeche profil">
    {#if $loading || (viewUserId && !viewedUser && !accountsError && !userError)}
        <!-- Platzhalter in der Form des Profils: Bild + Name, darunter Accounts -->
        <section class="hm-kopf ar-kopf profilkopf skelett" aria-hidden="true">
            <div class="wer-zeile">
                <span class="sk rund sk-avatar"></span>
                <div class="wer"><span class="sk sk-name"></span><span class="sk sk-unter"></span></div>
            </div>
        </section>
        {#each spiele as spiel (spiel.key)}
            <section class="hm-brett spiel">
                <div class="ar-brett-kopf"><h2 class="hm-zwischen">{spiel.titel}</h2></div>
                <div class="konten skelett" aria-hidden="true">
                    {#each Array(erwartet(spiel.key)) as _}
                        {@render kontoPlatz(spiel.key)}
                    {/each}
                </div>
            </section>
        {/each}
        <span class="nur-vorleser" role="status">Profil wird geladen …</span>
    {:else if !displayUser}
        <section class="hm-kopf ar-kopf">
            <h1 class="hm-titel mittel">
                {isViewingOthers ? 'Nicht gefunden' : 'Nicht angemeldet'}
            </h1>
            <p class="hm-satz">
                {isViewingOthers
                    ? userError ||
                      'Der angeforderte Benutzer konnte nicht gefunden werden.'
                    : 'Melde dich mit Discord an, um dein Profil zu sehen.'}
            </p>
        </section>
    {:else}
        {@const anzeigename =
            displayUser.nickname || displayUser.global_name || displayUser.username}
        {@const rollen = [
            displayUser.highest_role && displayUser.highest_role !== 'ADMIN'
                ? displayUser.highest_role
                : null,
            displayUser.is_admin ? 'Admin' : null,
        ].filter(Boolean)}
        <section class="hm-kopf ar-kopf profilkopf">
            <div class="wer-zeile">
                {#if displayUser.avatar}
                    <img src={displayUser.avatar} alt="" class="avatar" width="72" height="72" />
                {:else}
                    <span class="avatar platzhalter" aria-hidden="true"
                        >{anzeigename.charAt(0).toUpperCase()}</span
                    >
                {/if}
                <div class="wer">
                    <h1 class="hm-titel mittel">{anzeigename}</h1>
                    <p class="unter">
                        <span class="mono">@{displayUser.username}</span>
                        {#if rollen.length}<span class="rolle">{rollen.join(', ')}</span>{/if}
                    </p>
                </div>
            </div>
            <div class="hm-satz">
                {#if isViewingOthers}
                    <p class="admin-hinweis">Admin-Ansicht: Du siehst das Profil eines anderen Mitglieds.</p>
                {/if}
                <p>
                    Verknüpfte Accounts:
                    {#if !accountsLoading && hasInitialFetched && !accountsError}
                        {zusammenfassung(cocPlayerAccounts.length, crPlayerAccounts.length, bsPlayerAccounts.length)}.
                    {:else if !viewUserId && $user}
                        <!-- eigene Zahlen kennt die Anmeldung schon: gleicher Satz, nichts bricht um -->
                        {zusammenfassung(erwartet('coc'), erwartet('cr'), erwartet('bs'))}.
                    {:else}
                        <span class="ar-platz"></span> in Clash of Clans, <span class="ar-platz"></span> in Clash Royale, <span class="ar-platz"></span> in Brawl Stars.
                    {/if}
                    Antippen zeigt Details und Kickpunkte.
                </p>
            </div>
        </section>

        {#if accountsError}
            <div class="hm-brett">
                <p class="fehler" role="alert">{accountsError}</p>
                <button on:click={fetchPlayerAccounts} class="knopf zweit klein"
                    >Erneut versuchen</button
                >
            </div>
        {:else}
            {#each spiele as spiel (spiel.key)}
                {@const liste = accountsVon(
                    spiel.key,
                    cocPlayerAccounts,
                    crPlayerAccounts,
                    bsPlayerAccounts,
                )}
                <section class="hm-brett spiel">
                    <div class="ar-brett-kopf">
                        <h2 class="hm-zwischen">{spiel.titel}</h2>
                        {#if !accountsLoading && hasInitialFetched}
                            <span class="ar-zahl"
                                >{liste.length}
                                {liste.length === 1 ? 'Account' : 'Accounts'}</span
                            >
                        {/if}
                    </div>

                    {#if accountsLoading || !hasInitialFetched}
                        <div class="konten skelett" role="status" aria-busy="true">
                            <span class="nur-vorleser">Accounts werden geladen …</span>
                            {#each Array(erwartet(spiel.key)) as _}
                                {@render kontoPlatz(spiel.key)}
                            {/each}
                        </div>
                    {:else if liste.length === 0}
                        <p class="hm-leer">
                            Keine {spiel.leer} verknüpft. Verknüpfen kannst du sie auf unserem Discord-Server.
                        </p>
                    {:else}
                        <div class="konten">
                            {#each liste as player (player.tag)}
                                {@const icon = iconVon(player, spiel.key)}
                                {@const rolle = rolleVon(player, spiel.key)}
                                <div
                                    class="konto"
                                    on:click={() => openPlayerModal(player, spiel.key)}
                                    on:keydown={(e) => oeffnen(e, player, spiel.key)}
                                    role="button"
                                    tabindex="0"
                                >
                                    <div class="konto-kopf">
                                        {#if icon}
                                            <img
                                                src={icon}
                                                alt={iconText(player, spiel.key)}
                                                class="konto-icon"
                                                width="40"
                                                height="40"
                                            />
                                        {:else if spiel.key === 'cr'}
                                            <span class="konto-icon text"
                                                >{player.arena
                                                    ? ''
                                                    : `Lvl ${player.expLevel || '?'}`}</span
                                            >
                                        {:else}
                                            <span class="konto-icon"></span>
                                        {/if}
                                        <span class="wer">
                                            <span class="name">{player.nameDB || player.name}</span>
                                            <span class="unter">
                                                <span class="mono">{player.tag}</span>
                                                {#if rolle}<span class="rolle">{rollenName(rolle)}</span>{/if}
                                                {#if spiel.key === 'cr' && player.arena}
                                                    <span class="rolle"
                                                        >{player.arena.name ||
                                                            `Arena ${player.arena.id}`}</span
                                                    >
                                                {/if}
                                            </span>
                                        </span>
                                    </div>

                                    <dl class="kennzahlen">
                                        {#each kennzahlen(player, spiel.key) as k}
                                            <div>
                                                <dt>{k.label}</dt>
                                                <dd class="ar-zahl" class:gefahr={k.gefahr}>{k.wert}{#if k.gefahr}<span class="voll"> voll</span>{/if}</dd>
                                            </div>
                                        {/each}
                                    </dl>
                                    <svg class="pf" viewBox="0 0 16 16" aria-hidden="true"
                                        ><path
                                            d="M3 8h10M9 4l4 4-4 4"
                                            stroke="currentColor"
                                            stroke-width="1.6"
                                            fill="none"
                                            stroke-linecap="round"
                                            stroke-linejoin="round"
                                        /></svg
                                    >

                                    <ul class="clanzeilen">
                                        {#each clans(player, spiel.key) as c}
                                            <li>
                                                <span class="etikett">{c.label}</span>
                                                {#if c.obj && getClanBadgeUrl(c.obj)}
                                                    <img
                                                        src={getClanBadgeUrl(c.obj)}
                                                        alt=""
                                                        class="wappen"
                                                        width="20"
                                                        height="20"
                                                    />
                                                {/if}
                                                <span>{c.name}</span>
                                            </li>
                                        {/each}
                                    </ul>

                                    {#if player.activeKickpoints && player.activeKickpoints.length > 0}
                                        <div class="kp-liste">
                                            <span class="etikett">Aktive Kickpunkte</span>
                                            {#each player.activeKickpoints as kp}
                                                <div class="kp-zeile">
                                                    <span class="ar-zahl">+{kp.amount}</span>
                                                    <span>{kp.description}</span>
                                                    <span class="ar-zahl leise"
                                                        >{new Date(kp.date).toLocaleDateString('de-DE')}</span
                                                    >
                                                </div>
                                            {/each}
                                        </div>
                                    {/if}
                                </div>
                            {/each}
                        </div>
                    {/if}
                </section>
            {/each}
        {/if}
    {/if}
</div>

{#snippet kontoPlatz(game: GameType)}
    <!-- dieselben Klassen wie eine echte Account-Zeile, damit die Höhe stimmt -->
    <div class="konto platz">
        <div class="konto-kopf">
            <span class="sk rund konto-icon"></span>
            <span class="wer">
                <span class="name"><span class="sk sk-zeile breit"></span></span>
                <span class="unter"><span class="sk sk-zeile"></span></span>
            </span>
        </div>
        <dl class="kennzahlen">
            {#each Array(KENNZAHL_ZAHL[game]) as _}
                <div><dt><span class="sk sk-zeile kurz"></span></dt><dd><span class="sk sk-zeile kurz"></span></dd></div>
            {/each}
        </dl>
        <span class="pf"></span>
        <ul class="clanzeilen"><li><span class="sk sk-zeile breit"></span></li></ul>
    </div>
{/snippet}

<PlayerDetailModal
    isOpen={!!selectedPlayer}
    player={selectedPlayer}
    gameType={selectedGameType}
    {theme}
    onClose={closePlayerModal}
    hasKickpointAccess={!!(
        $user?.is_admin ||
        (viewUserId && $user && viewUserId === $user.discord_id)
    )}
/>

<style>
    /* Kopf: Bild + Name links, Satz mit den Zahlen rechts */
    .wer-zeile {
        display: flex;
        align-items: center;
        gap: 24px;
        min-width: 0;
    }
    .profilkopf .wer {
        min-width: 0;
    }
    .profilkopf h1 {
        overflow-wrap: anywhere;
        margin-bottom: 8px;
    }
    .profilkopf .hm-satz p + p {
        margin-top: 8px;
    }
    .admin-hinweis {
        color: var(--text);
        font-weight: 700;
    }
    .sk-avatar {
        width: 72px;
        height: 72px;
        flex: none;
    }
    .sk-name {
        height: 48px;
        width: min(280px, 50vw);
        margin-bottom: 12px;
    }
    .sk-unter {
        height: 14px;
        width: 140px;
    }
    .avatar {
        width: 72px;
        height: 72px;
        border-radius: 50%;
        object-fit: cover;
        flex: none;
        box-shadow: 0 0 0 1px var(--linie);
    }
    .avatar.platzhalter {
        display: inline-flex;
        align-items: center;
        justify-content: center;
        background: var(--fl);
        font-size: var(--h-m);
        font-weight: 700;
    }
    .unter {
        font-size: var(--h-s);
        color: var(--leise);
    }
    .unter .rolle {
        margin-left: 12px;
    }

    /* Ein Brett je Spiel; die Accounts als dichte Zeilen mit Haarlinien */
    .spiel + .spiel {
        margin-top: 24px;
    }
    .konten {
        border-top: 1px solid var(--linie);
    }
    .konto {
        display: grid;
        grid-template-columns: minmax(0, 1fr) auto 16px;
        grid-template-areas:
            'kopf kennzahlen pf'
            'clans clans clans'
            'kp kp kp';
        gap: 8px 32px;
        align-items: center;
        padding: 14px 8px;
        margin: 0 -8px;
        border-bottom: 1px solid var(--linie);
        border-radius: var(--radius);
        cursor: pointer;
    }
    .konto:last-child {
        border-bottom: 0;
    }
    .konto:hover:not(.platz) {
        background: rgb(242 233 216 / 0.04);
    }
    .konto:hover .pf {
        color: var(--akzent);
    }
    .konto.platz {
        cursor: default;
    }
    .konto-kopf {
        grid-area: kopf;
        display: grid;
        grid-template-columns: 40px minmax(0, 1fr);
        gap: 16px;
        align-items: center;
        min-width: 0;
    }
    .konto-icon {
        width: 40px;
        height: 40px;
        object-fit: contain;
    }
    .konto-icon.text {
        display: inline-flex;
        align-items: center;
        justify-content: center;
        font-size: var(--h-s);
        color: var(--leise);
    }
    .konto .wer {
        display: flex;
        flex-direction: column;
        min-width: 0;
    }
    .konto .name {
        font-size: var(--h-m);
        font-weight: 700;
        line-height: 1.25;
        overflow-wrap: anywhere;
    }
    .konto .unter {
        line-height: 1.5;
    }
    .pf {
        grid-area: pf;
        width: 16px;
        height: 16px;
        color: var(--leise);
    }
    .kennzahlen {
        grid-area: kennzahlen;
        display: flex;
        gap: 28px;
        text-align: right;
    }
    .kennzahlen dt {
        font-size: var(--h-s);
        color: var(--leise);
        line-height: 1.5;
    }
    .kennzahlen dd {
        font-size: var(--h-s);
        font-weight: 700;
        line-height: 1.5;
    }
    .kennzahlen dd.gefahr {
        color: #f0b3a3;
    }
    .voll {
        font-weight: 400;
    }
    .etikett {
        color: var(--leise);
    }
    .clanzeilen {
        grid-area: clans;
        list-style: none;
        display: flex;
        flex-wrap: wrap;
        gap: 4px 24px;
        padding-left: 56px;
        font-size: var(--h-s);
        line-height: 1.5;
    }
    .clanzeilen li {
        display: inline-flex;
        align-items: center;
        gap: 8px;
        min-width: 0;
    }
    .wappen {
        width: 20px;
        height: 20px;
        object-fit: contain;
    }
    .kp-liste {
        grid-area: kp;
        padding-left: 56px;
        display: flex;
        flex-direction: column;
        gap: 4px;
        font-size: var(--h-s);
    }
    .kp-zeile {
        display: grid;
        grid-template-columns: 32px minmax(0, 1fr) auto;
        gap: 12px;
    }
    /* Platzhalter-Zeilen: Höhe einer Textzeile, damit die Zeile so hoch wird wie eine echte */
    .konto .sk-zeile {
        display: inline-block;
        height: 0.85em;
        width: 96px;
        vertical-align: middle;
    }
    .sk-zeile.breit {
        width: 160px;
    }
    .sk-zeile.kurz {
        width: 48px;
    }
    @media (max-width: 720px) {
        .wer-zeile {
            gap: 16px;
        }
        .avatar,
        .sk-avatar {
            width: 56px;
            height: 56px;
        }
        .konto {
            grid-template-columns: minmax(0, 1fr) 16px;
            grid-template-areas: 'kopf pf' 'kennzahlen kennzahlen' 'clans clans' 'kp kp';
        }
        .kennzahlen {
            display: grid;
            grid-template-columns: repeat(3, minmax(0, 1fr));
            text-align: left;
            gap: 4px 16px;
            padding-left: 56px;
        }
        .kennzahlen dt {
            line-height: 1.25;
        }
        .kp-zeile {
            grid-template-columns: 24px minmax(0, 1fr);
        }
        .kp-zeile > :last-child {
            grid-column: 2;
        }
    }
</style>
