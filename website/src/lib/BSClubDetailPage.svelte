<script lang="ts">
    import { createEventDispatcher } from 'svelte';
    import { passtZurSuche } from './suche';
    import ClansKopf from './heim/clans-kopf.svelte';
    import './heim/clans-kader.css';
    import { aufstellung } from './heim/clans-daten';
    import { user, userOverride, hasRequiredRole } from './auth';
    import PlayerDetailModal from './PlayerDetailModal.svelte';
    import {
        ROLE_ORDER,
        getRoleDisplay,
        isRoleWrong,
        getPlayerName,
    } from './roleUtils';

    export let theme: 'dark' | 'light' = 'dark';
    export let apiBaseUrl: string;
    export let clanTag: string;
    export let backPath: string = '/bs/clans';

    const dispatch = createEventDispatcher<{ navigate: string }>();

    // Brawl Stars kennt keine Arenen, keine Spenden und keine Kriegssterne.
    // Deshalb eine eigene Seite statt einer Kopie der CR-Seite: dort waere die
    // Haelfte der Felder dauerhaft leer geblieben.
    interface Club {
        tag: string;
        name: string;
        description: string;
        type: string;
        badgeId: number;
        badgeUrls?: { large: string; medium: string; small: string };
        requiredTrophies: number;
        trophies: number;
        members: number;
        // aus dem Bot
        nameDB?: string;
        maxKickpoints?: number;
        kickpointsExpireAfterDays?: number;
        kickpointReasons?: Array<{ name: string; amount: number }>;
    }

    interface Player {
        tag: string;
        name: string;
        role: string;
        trophies: number;
        icon?: { id: number };
        nameDB?: string;
        userId?: string;
        isLinked?: boolean;
        nickname?: string;
        avatar?: string;
        global_name?: string;
        username?: string;
        totalKickpoints?: number;
        activeKickpointsCount?: number;
        activeKickpointsSum?: number;
        activeKickpoints?: any[];
        in_supercell?: boolean;
        in_upstream?: boolean;
        is_new?: boolean;
        is_left?: boolean;
        isHidden?: boolean;
        upstream_name?: string;
        upstream_role?: string;
    }

    let club: Club | null = null;
    let members: Player[] = [];
    let loading = true;
    let error: string | null = null;
    let searchQuery = '';
    let reiter: 'mitglieder' | 'top' | 'kickpunkte' = 'mitglieder';
    let selectedPlayer: Player | null = null;
    let playerDetailsLoading = false;

    function normalizeTag(tag: string | undefined | null): string {
        return (tag || '').trim().replace(/^#/, '').toUpperCase();
    }

    $: viewerIsInClub = !!(
        $user &&
        members.some((m) =>
            ($user.linked_bs_players || []).some(
                (linkedTag: string) =>
                    normalizeTag(linkedTag) === normalizeTag(m.tag),
            ),
        )
    );
    $: viewerIsCoLeader = !!(
        $user &&
        members.some(
            (m) =>
                ($user.linked_bs_players || []).some(
                    (linkedTag: string) =>
                        normalizeTag(linkedTag) === normalizeTag(m.tag),
                ) &&
                ['president', 'vicePresident', 'leader', 'coLeader'].includes(
                    m.role,
                ),
        )
    );
    $: hasPrivilegedAccess = !!(
        $user?.is_admin ||
        viewerIsCoLeader ||
        ($userOverride && hasRequiredRole($user?.highest_role, 'COLEADER'))
    );
    $: hasKickpointAccess = !!(hasPrivilegedAccess || viewerIsInClub);

    function toNumber(value: number | string | undefined): number {
        if (typeof value === 'number') return value;
        if (typeof value === 'string') {
            const parsed = Number(value);
            return Number.isFinite(parsed) ? parsed : 0;
        }
        return 0;
    }

    function getActiveKickpointSum(member: Player): number {
        if (member.activeKickpointsSum !== undefined) {
            return toNumber(member.activeKickpointsSum);
        }
        return (member.activeKickpoints || []).reduce(
            (sum, kp) => sum + toNumber(kp?.amount),
            0,
        );
    }

    function isAtKickpointLimit(member: Player): boolean {
        const max = toNumber(club?.maxKickpoints);
        return max > 0 && getActiveKickpointSum(member) >= max;
    }

    /**
     * Das Wappen kommt von Brawlify — Supercell liefert fuer Brawl Stars nur
     * die Nummer, keine Adresse. Das Backend setzt daraus schon eine
     * badgeUrls-Struktur zusammen; hier steht nur der Rueckfall.
     */
    function badgeUrl(c: Club | null): string {
        if (!c) return '';
        return (
            c.badgeUrls?.large ||
            (c.badgeId
                ? `https://cdn.brawlify.com/club-badges/regular/${c.badgeId}.png`
                : '')
        );
    }

    function icon(id: number | undefined): string {
        return id
            ? `https://cdn.brawlify.com/profile-icons/regular/${id}.png`
            : '';
    }

    function hideOnError(event: Event) {
        (event.currentTarget as HTMLImageElement).style.display = 'none';
    }

    function clubTypeDisplay(type: string | undefined): string {
        switch (type) {
            case 'open':
                return 'Offen';
            case 'inviteOnly':
                return 'Nur auf Einladung';
            case 'closed':
                return 'Geschlossen';
            default:
                return type || 'Unbekannt';
        }
    }

    async function fetchClubData() {
        loading = true;
        error = null;
        try {
            const encodedTag = encodeURIComponent(clanTag);
            // Club und Mitglieder gleichzeitig anfragen (vorher nacheinander, Lauf ui-gefuehl)
            const mitgliederAnfrage = fetch(
                `${apiBaseUrl}/api/bs/clans/${encodedTag}/members`,
                { credentials: 'include' },
            );
            mitgliederAnfrage.catch(() => {});
            const clubRes = await fetch(
                `${apiBaseUrl}/api/bs/clans/${encodedTag}`,
                { credentials: 'include' },
            );
            if (!clubRes.ok) throw new Error('Club nicht gefunden');
            club = await clubRes.json();

            const membersRes = await mitgliederAnfrage;
            if (!membersRes.ok)
                throw new Error('Mitglieder konnten nicht geladen werden');
            const membersData = await membersRes.json();
            members = Array.isArray(membersData) ? membersData : [];

            members.sort((a, b) => {
                const rA = ROLE_ORDER[a.role] || 99;
                const rB = ROLE_ORDER[b.role] || 99;
                if (rA !== rB) return rA - rB;
                return (b.trophies || 0) - (a.trophies || 0);
            });
        } catch (e) {
            error = e instanceof Error ? e.message : 'Unbekannter Fehler';
        } finally {
            loading = false;
        }
    }

    // Zählt jede Auswahl: kommen Details an, nachdem das Fenster zu ist oder ein anderer
    // Spieler gewählt wurde, werden sie verworfen (das Fenster ist jetzt schon beim Laden offen).
    let auswahlNr = 0;

    async function selectPlayer(player: Player) {
        const nr = ++auswahlNr;
        selectedPlayer = player;
        playerDetailsLoading = true;
        try {
            const encodedTag = encodeURIComponent(player.tag);
            const [res, kpRes, idRes] = await Promise.all([
                fetch(`${apiBaseUrl}/api/bs/players/${encodedTag}`, {
                    credentials: 'include',
                }),
                fetch(
                    `${apiBaseUrl}/api/bs/players/${encodedTag}/kickpoints/details`,
                    { credentials: 'include' },
                ),
                fetch(`${apiBaseUrl}/api/bs/players/${encodedTag}/identity`, {
                    credentials: 'include',
                }),
            ]);

            const detailed = res.ok ? await res.json() : {};
            const kickpoints = kpRes.ok ? await kpRes.json() : [];
            const identity = idRes.ok ? await idRes.json() : {};

            if (nr !== auswahlNr || !selectedPlayer) return;
            selectedPlayer = {
                ...player,
                ...detailed,
                ...identity,
                activeKickpoints: kickpoints,
            };
        } catch (e) {
            console.error('Spielerdetails konnten nicht geladen werden:', e);
        } finally {
            if (nr === auswahlNr) playerDetailsLoading = false;
        }
    }

    $: if (clanTag) {
        fetchClubData();
    }

    $: topByTrophies = [...members]
        .sort((a, b) => (b.trophies || 0) - (a.trophies || 0))
        .slice(0, 3);

    $: filteredMembers = members
        .filter((m) => !m.is_new && !m.isHidden)
        .filter((m) => passtZurSuche(getPlayerName(m), m.tag, searchQuery));

    // Nur der Bot weiss, wer eigentlich welchen Rang haben sollte. Weicht der
    // Rang im Spiel davon ab, faellt das hier auf.
    function rangFalsch(m: Player): boolean {
        return isRoleWrong(m.role, m.upstream_role, false);
    }

    $: reihen = aufstellung(filteredMembers, 'bs');
    $: zurueckText = backPath === '/my-clans' ? 'Deine Clans' : backPath === '/admin/clans' ? 'Clan-Verwaltung' : 'Alle Clubs';
    function zurueck() {
        dispatch('navigate', backPath.startsWith('/') ? backPath.substring(1) : backPath);
    }
    const zahl = (n: number | undefined | null) => (n ?? 0).toLocaleString('de-DE');
    $: kopfZahlen = club
        ? [
              { wert: zahl(club.trophies), etikett: 'Trophäen gesamt' },
              { wert: `${members.length}/30`, etikett: 'Mitglieder' },
              { wert: zahl(club.requiredTrophies), etikett: 'Trophäen zum Beitritt' },
          ]
        : [];
    $: kopfEck = club
        ? [{ etikett: 'Beitritt', wert: club.type === 'open' ? 'offen' : club.type === 'inviteOnly' ? 'auf Einladung' : club.type === 'closed' ? 'geschlossen' : clubTypeDisplay(club.type) }]
        : [];
</script>

<div class="kd-seite hm-seite">
    {#if loading}
        <!-- Platzhalter in der Form der Seite statt Kreisel (Lauf ui-gefuehl) -->
        <div class="skelett" role="status" aria-busy="true">
            <span class="nur-vorleser">Club wird geladen …</span>
            <div class="kd-sk-kopf" aria-hidden="true">
                <span class="sk kd-sk-wimpel"></span>
                <span class="kd-sk-text">
                    <span class="sk kd-sk-name"></span>
                    <span class="sk kd-sk-tag"></span>
                    <span class="sk kd-sk-zeile"></span>
                    <span class="kd-sk-zahlen"><span class="sk"></span><span class="sk"></span><span class="sk"></span></span>
                </span>
            </div>
        </div>
    {:else if error}
        <div class="kd-fehler">
            <h1 class="hm-titel mittel">Club nicht erreichbar</h1>
            <p>{error}. Meist hilft es, es in ein paar Sekunden noch einmal zu versuchen.</p>
            <div class="kd-knoepfe">
                <button class="knopf zweit" on:click={fetchClubData}>Erneut versuchen</button>
                <button class="hm-link" on:click={zurueck}>Zurück zu {zurueckText}</button>
            </div>
        </div>
    {:else if club}
        <ClansKopf
            typ="bs"
            wappen={badgeUrl(club)}
            name={club.nameDB || club.name}
            tag={club.tag}
            beschreibung={(club.description || '').replace(/\|/g, '\n')}
            zurueck={zurueckText}
            onZurueck={zurueck}
            zahlen={kopfZahlen}
            eckdaten={kopfEck}
        />

        <div class="hm-reiter kd-reiter" role="tablist" aria-label="Bereiche">
            <button role="tab" aria-selected={reiter === 'mitglieder'} class:aktiv={reiter === 'mitglieder'} on:click={() => (reiter = 'mitglieder')}>Mitglieder <span class="kd-zaehl">{filteredMembers.length}</span></button>
            <button role="tab" aria-selected={reiter === 'top'} class:aktiv={reiter === 'top'} on:click={() => (reiter = 'top')}>Meiste Trophäen</button>
            {#if hasPrivilegedAccess && (club.maxKickpoints || club.kickpointReasons?.length)}
                <button role="tab" aria-selected={reiter === 'kickpunkte'} class:aktiv={reiter === 'kickpunkte'} on:click={() => (reiter = 'kickpunkte')}>Kickpunkte</button>
            {/if}
        </div>

        {#if reiter === 'kickpunkte' && hasPrivilegedAccess && (club.maxKickpoints || club.kickpointReasons?.length)}
            <section class="kd-abschnitt kd-schmal">
                {#if club.maxKickpoints || club.kickpointsExpireAfterDays}
                    <dl class="kd-eckzahlen">
                        {#if club.maxKickpoints}
                            <div><dd>{club.maxKickpoints}</dd><dt>Grenze</dt></div>
                        {/if}
                        {#if club.kickpointsExpireAfterDays}
                            <div><dd>{club.kickpointsExpireAfterDays} Tage</dd><dt>Verfall nach</dt></div>
                        {/if}
                    </dl>
                {/if}
                {#if club.kickpointReasons?.length}
                    <div class="kd-liste">
                        {#each [...club.kickpointReasons].sort((a, b) => b.amount - a.amount) as reason}
                            <div class="kd-paar">
                                <span>{reason.name}</span>
                                <span class="kd-zahl">+{reason.amount}</span>
                            </div>
                        {/each}
                    </div>
                {/if}
            </section>
        {:else if reiter === 'top'}
            <section class="kd-abschnitt kd-schmal">
                <div class="kd-liste">
                    {#each topByTrophies as m, i}
                        <button class="kd-paar" on:click={() => selectPlayer(m)}>
                            <span><span class="kd-platz">{i + 1}.</span> {getPlayerName(m)}</span>
                            <span class="kd-zahl">{(m.trophies || 0).toLocaleString('de-DE')}</span>
                        </button>
                    {:else}
                        <p class="kd-hinweis">Noch keine Mitglieder geladen.</p>
                    {/each}
                </div>
            </section>
        {:else}
            <div class="kd-werkzeug">
                <label class="kd-suche">
                    Mitglieder suchen
                    <input type="search" placeholder="Name oder Tag, z. B. #2PQ…" autocomplete="off" bind:value={searchQuery} />
                </label>
                <p class="kd-treffer">{#if searchQuery.trim()}{filteredMembers.length} von {members.length} Mitgliedern{:else}{filteredMembers.length} Mitglieder in der Aufstellung{/if}</p>
            </div>
            {#if filteredMembers.length === 0}
                {#if searchQuery.trim()}
                    <p class="kd-hinweis">Niemand passt zu „{searchQuery.trim()}“. Name oder Tag (mit oder ohne #) genügen, auch Teile davon.</p>
                {:else}
                    <p class="kd-hinweis">In diesem Club ist gerade niemand eingetragen.</p>
                {/if}
            {:else}
                {#each reihen as r (r.rang)}
                    <section class="kd-reihe" aria-labelledby="kd-r-{r.rang}">
                        <h2 class="kd-rang" id="kd-r-{r.rang}"><span class="hm-gravur">{r.titel}</span> <span class="kd-zaehl">{r.liste.length}</span></h2>
                        <div class="kd-spalten" class:eine={r.liste.length < 4}>
                            {#each r.liste as member (member.tag)}
                                <button class="kd-zeile" on:click={() => selectPlayer(member)}>
                                    {#if icon(member.icon?.id)}
                                        <img class="kd-bild" src={icon(member.icon?.id)} alt="" width="32" height="32" loading="lazy" on:error={hideOnError} />
                                    {:else}
                                        <span class="kd-bild"></span>
                                    {/if}
                                    <span class="kd-wer">
                                        <span class="kd-name">
                                            {getPlayerName(member)}
                                            {#if member.isLinked || member.userId}<span class="kd-verknuepft" title="Mit Discord verknüpft"><span class="nur-vorleser">, mit Discord verknüpft</span></span>{/if}
                                        </span>
                                        <span class="mono">{member.tag}</span>
                                        {#if rangFalsch(member)}
                                            <span class="kd-warnwort">Rolle beim Bot: {getRoleDisplay(member.upstream_role || '', 'bs')}</span>
                                        {/if}
                                    </span>
                                    <span class="kd-wert">
                                        {#if hasKickpointAccess && getActiveKickpointSum(member) > 0}
                                            <span class:kd-kp={isAtKickpointLimit(member)} class:kd-leise={!isAtKickpointLimit(member)}>{getActiveKickpointSum(member)} KP{#if isAtKickpointLimit(member)}<span class="nur-vorleser">, Grenze erreicht</span>{/if}</span>
                                        {/if}
                                        <b class="kd-troph">{(member.trophies || 0).toLocaleString('de-DE')}</b><span class="nur-vorleser"> Trophäen</span>
                                    </span>
                                </button>
                            {/each}
                        </div>
                    </section>
                {/each}
            {/if}
        {/if}
    {/if}
</div>

<PlayerDetailModal
    isOpen={!!selectedPlayer}
    laedt={playerDetailsLoading}
    player={selectedPlayer}
    gameType="bs"
    {theme}
    onClose={() => (selectedPlayer = null)}
    {hasKickpointAccess}
    isAdmin={$user?.is_admin}
    onNavigateToProfile={(userId) => dispatch('navigate', `profile/${userId}`)}
/>

<style>
    .kd-troph {
        display: inline-block;
        min-width: 6ch;
        margin-left: 12px;
    }
</style>
