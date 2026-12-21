<script lang="ts">
    import { onMount } from 'svelte';
    import { user, loading, fetchUser, getApiPrefix } from './auth';
    import PlayerDetailModal from './PlayerDetailModal.svelte';
    import Skelett from './Skelett.svelte';
    import type { GameType } from './auth';
    import { getClanBadgeUrl } from './clanDisplay';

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

<div class="profil">
    {#if $loading || (viewUserId && !viewedUser && !accountsError && !userError)}
        <!-- Platzhalter in der Form des Profils: Bild + Name, darunter Accounts -->
        <section class="profilkopf skelett" aria-hidden="true">
            <span class="sk rund sk-avatar"></span>
            <div class="wer"><span class="sk sk-name"></span><span class="sk sk-unter"></span></div>
        </section>
        <section class="abschnitt spiel"><Skelett anzahl={2} hoch titel="Profil wird geladen" /></section>
    {:else if !displayUser}
        <section class="seitenkopf">
            <h1 class="d">
                {isViewingOthers ? 'Nicht gefunden' : 'Nicht angemeldet'}
            </h1>
            <p class="neben">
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
        <section class="profilkopf">
            {#if displayUser.avatar}
                <img src={displayUser.avatar} alt="" class="avatar" width="72" height="72" />
            {:else}
                <span class="avatar platzhalter" aria-hidden="true"
                    >{anzeigename.charAt(0).toUpperCase()}</span
                >
            {/if}
            <div class="wer">
                <h1 class="d">{anzeigename}</h1>
                <p class="unter">
                    <span class="mono">@{displayUser.username}</span>
                    {#if rollen.length}<span class="rolle">{rollen.join(', ')}</span>{/if}
                </p>
                {#if isViewingOthers}
                    <p class="unter admin-hinweis">
                        Admin-Ansicht: Du betrachtest das Profil eines anderen Mitglieds.
                    </p>
                {/if}
            </div>
        </section>

        {#if accountsError}
            <div class="rand-x">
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
                <section class="abschnitt spiel">
                    <div class="abschnitt-kopf">
                        <h2>{spiel.titel}</h2>
                        {#if !accountsLoading && hasInitialFetched}
                            <span class="unter"
                                >{liste.length}
                                {liste.length === 1 ? 'Account' : 'Accounts'}</span
                            >
                        {/if}
                    </div>

                    {#if accountsLoading || !hasInitialFetched}
                        <Skelett anzahl={2} hoch titel="Accounts werden geladen" />
                    {:else if liste.length === 0}
                        <p class="hinweis">
                            Keine {spiel.leer} verknüpft. Verknüpfen kannst du sie auf unserem Discord-Server.
                        </p>
                    {:else}
                        <div class="liste">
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
                                            <span class="konto-icon text unter"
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
                                                {#if rolle}<span class="rolle">{rolle}</span>{/if}
                                                {#if spiel.key === 'cr' && player.arena}
                                                    <span class="rolle"
                                                        >{player.arena.name ||
                                                            `Arena ${player.arena.id}`}</span
                                                    >
                                                {/if}
                                            </span>
                                        </span>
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
                                    </div>

                                    <dl class="kennzahlen">
                                        {#each kennzahlen(player, spiel.key) as k}
                                            <div>
                                                <dt class="unter">{k.label}</dt>
                                                <dd class="mono" class:gefahr={k.gefahr}>{k.wert}</dd>
                                            </div>
                                        {/each}
                                    </dl>

                                    <ul class="clanzeilen">
                                        {#each clans(player, spiel.key) as c}
                                            <li>
                                                <span class="unter">{c.label}</span>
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
                                            <span class="unter">Aktive Kickpunkte</span>
                                            {#each player.activeKickpoints as kp}
                                                <div class="kp-zeile">
                                                    <span class="mono">+{kp.amount}</span>
                                                    <span>{kp.description}</span>
                                                    <span class="mono leise"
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
    .sk-avatar {
        width: 72px;
        height: 72px;
        flex: none;
    }
    .sk-name {
        height: 40px;
        width: min(280px, 60vw);
        margin-bottom: 10px;
    }
    .sk-unter {
        height: 14px;
        width: 140px;
    }
    .rand-x {
        padding: 32px var(--rand) 0;
    }
    .profilkopf {
        display: flex;
        align-items: center;
        gap: 24px;
        padding: 48px var(--rand) 32px;
        border-bottom: 1px solid var(--linie);
    }
    .avatar {
        width: 72px;
        height: 72px;
        border-radius: 50%;
        object-fit: cover;
        flex: none;
    }
    .avatar.platzhalter {
        display: inline-flex;
        align-items: center;
        justify-content: center;
        background: var(--fl);
        box-shadow: inset 0 0 0 1px var(--linie);
        font-size: var(--t-xl);
        font-weight: 600;
    }
    .profilkopf .wer {
        min-width: 0;
    }
    .profilkopf h1 {
        font-size: clamp(2rem, 5vw, 3.25rem);
        overflow-wrap: anywhere;
        margin-bottom: 8px;
    }
    .unter .rolle {
        margin-left: 12px;
    }
    .admin-hinweis {
        margin-top: 8px;
        color: var(--eis);
    }
    .spiel {
        padding-top: 48px;
        padding-bottom: 48px;
    }
    .spiel :global(.abschnitt-kopf) {
        margin-bottom: 16px;
    }
    .spiel :global(.abschnitt-kopf h2) {
        font-size: var(--t-xl);
        letter-spacing: -0.02em;
    }
    .konto {
        display: grid;
        grid-template-columns: minmax(0, 1fr) auto;
        grid-template-areas:
            'kopf kennzahlen'
            'clans clans'
            'kp kp';
        gap: 12px 32px;
        align-items: center;
        padding: 16px 12px;
        margin: 0 -12px;
        border-bottom: 1px solid var(--linie);
        border-radius: var(--radius);
        cursor: pointer;
        transition: background var(--t-base) var(--ease);
    }
    .konto:hover {
        background: rgba(255, 255, 255, 0.03);
    }
    .konto:hover .pf {
        transform: translateX(3px);
        color: var(--akzent);
    }
    .konto-kopf {
        grid-area: kopf;
        display: grid;
        grid-template-columns: 40px minmax(0, 1fr) 16px;
        gap: 16px;
        align-items: center;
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
    }
    .konto .wer {
        display: flex;
        flex-direction: column;
        min-width: 0;
    }
    .konto .name {
        font-size: var(--t-l);
        font-weight: 600;
        letter-spacing: -0.02em;
        overflow-wrap: anywhere;
    }
    .konto .pf {
        color: var(--leise);
    }
    .kennzahlen {
        grid-area: kennzahlen;
        display: flex;
        gap: 32px;
        text-align: right;
    }
    .kennzahlen dd {
        font-size: var(--t-l);
        line-height: 1.2;
    }
    .kennzahlen dd.gefahr {
        color: #ffb4a8;
    }
    .clanzeilen {
        grid-area: clans;
        list-style: none;
        display: flex;
        flex-wrap: wrap;
        gap: 4px 24px;
        padding-left: 56px;
        font-size: var(--t-s);
    }
    .clanzeilen li {
        display: inline-flex;
        align-items: center;
        gap: 8px;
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
        font-size: var(--t-s);
    }
    .kp-zeile {
        display: grid;
        grid-template-columns: 40px minmax(0, 1fr) auto;
        gap: 12px;
    }
    @media (max-width: 720px) {
        .profilkopf {
            gap: 16px;
        }
        .avatar {
            width: 56px;
            height: 56px;
        }
        .konto {
            grid-template-columns: 1fr;
            grid-template-areas: 'kopf' 'kennzahlen' 'clans' 'kp';
        }
        .kennzahlen {
            justify-content: flex-start;
            text-align: left;
            gap: 24px;
            flex-wrap: wrap;
            padding-left: 56px;
        }
        .clanzeilen,
        .kp-liste {
            padding-left: 56px;
        }
    }
</style>
