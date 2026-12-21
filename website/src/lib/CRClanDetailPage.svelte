<script lang="ts">
    import { onMount, createEventDispatcher } from 'svelte';
    import { passtZurSuche } from './suche';
    import ClansKopf from './heim/clans-kopf.svelte';
    import './heim/clans-kader.css';
    import { aufstellung } from './heim/clans-daten';
    import { user, userOverride, hasRequiredRole } from './auth';
    import PlayerDetailModal from './PlayerDetailModal.svelte';
    import {
        badgeNameFromId,
        getArenaNum,
        getArenaImageUrl,
        hideOnError,
    } from './crUtils';
    import { getClanBadgeUrl } from './clanDisplay';
    import {
        ROLE_ORDER,
        getRoleDisplay,
        isRoleWrong,
        getPlayerName,
    } from './roleUtils';

    export let theme: 'dark' | 'light' = 'dark';
    export let apiBaseUrl: string;
    export let clanTag: string;
    export let backPath: string = '/cr/clans';

    const dispatch = createEventDispatcher<{
        navigate: string;
    }>();

    interface Clan {
        tag: string;
        name: string;
        type: string;
        description: string;
        location: { name: string };
        badgeUrls: { large: string; medium: string; small: string };
        badgeId: number;
        clanScore: number;
        clanWarTrophies: number;
        requiredTrophies: number;
        donationsPerWeek: number;
        members: number;
        clanChestStatus?: string;
        clanChestLevel?: number;
        // Upstream data
        maxKickpoints?: number;
        minSeasonWins?: number;
        kickpointsExpireAfterDays?: number;
        kickpointReasons?: Array<{ name: string; amount: number }>;
    }

    interface Player {
        tag: string;
        name: string;
        role: string;
        expLevel: number;
        arena?: { id: number; name: string };
        trophies: number;
        donations: number;
        donationsReceived: number;
        clanRank: number;
        previousClanRank: number;
        clanChestPoints?: number;
        // Upstream data (if available)
        userId?: string;
        isLinked?: boolean;
        discordId?: string;
        nickname?: string;
        avatar?: string;
        totalKickpoints?: number;
        activeKickpointsCount?: number;
        activeKickpointsSum?: number;
        activeKickpoints?: any[];
        // Mixed API Data
        username?: string;
        global_name?: string;
        in_supercell?: boolean;
        in_upstream?: boolean;
        is_diff?: boolean;
        is_new?: boolean;
        is_left?: boolean;
        is_dirty?: boolean;
        isHidden?: boolean;
        upstream_name?: string;
        upstream_role?: string;
        upstream_expLevel?: number;
    }

    interface KickpointCarrier {
        activeKickpointsSum?: number | string;
        activeKickpointsCount?: number | string;
        activeKickpoints?: Array<{ amount?: number | string }>;
    }

    let clan: Clan | null = null;
    let members: Player[] = [];
    let loading = true;
    let error: string | null = null;
    let searchQuery = '';
    let selectedPlayer: Player | null = null;
    let playerDetailsLoading = false;
    let enrichedTags = new Set<string>();
    let reiter: 'mitglieder' | 'status' | 'top' | 'regeln' | 'leitung' = 'mitglieder';

    function zurueck() {
        dispatch('navigate', backPath.startsWith('/') ? backPath.substring(1) : backPath);
    }

    // Die Clanfuehrung gilt in Clash Royale ueber alle Clans hinweg (Issue #24).
    // Sie kommt aus den Discord-Rollen und nicht aus der Mitgliederliste
    // dieses Clans — dort steht je nach Clan ein Zweit- oder Viertaccount.
    interface CrLeitung {
        userId: string;
        highestAccountTag: string;
        highestAccountName: string;
    }
    let crLeitung: CrLeitung[] = [];

    function normalizeTag(tag: string | undefined | null): string {
        return (tag || '').trim().replace(/^#/, '').toUpperCase();
    }

    $: viewerIsInClan = !!(
        $user &&
        members.some((m) =>
            ($user.linked_cr_players || []).some(
                (linkedTag) => normalizeTag(linkedTag) === normalizeTag(m.tag),
            ),
        )
    );
    $: viewerIsCoLeader = !!(
        $user &&
        members.some(
            (m) =>
                ($user.linked_cr_players || []).some(
                    (linkedTag) =>
                        normalizeTag(linkedTag) === normalizeTag(m.tag),
                ) &&
                (m.role === 'coLeader' || m.role === 'leader'),
        )
    );
    $: hasPrivilegedAccess = !!(
        $user?.is_admin ||
        viewerIsCoLeader ||
        ($userOverride && hasRequiredRole($user?.highest_role, 'COLEADER'))
    );
    $: hasKickpointAccess = !!(hasPrivilegedAccess || viewerIsInClan);

    function toNumber(value: number | string | undefined): number {
        if (typeof value === 'number') return value;
        if (typeof value === 'string') {
            const parsed = Number(value);
            return Number.isFinite(parsed) ? parsed : 0;
        }
        return 0;
    }

    function getActiveKickpointSum(member: KickpointCarrier): number {
        if (member.activeKickpointsSum !== undefined) {
            return toNumber(member.activeKickpointsSum);
        }

        return (member.activeKickpoints || []).reduce(
            (sum, kickpoint) => sum + toNumber(kickpoint.amount),
            0,
        );
    }

    function getActiveKickpointCount(member: KickpointCarrier): number {
        if (member.activeKickpointsCount !== undefined) {
            return toNumber(member.activeKickpointsCount);
        }

        return member.activeKickpoints?.length || 0;
    }

    function isAtKickpointLimit(member: {
        activeKickpointsSum?: number;
    }): boolean {
        const maxKickpoints = toNumber(clan?.maxKickpoints);

        return (
            maxKickpoints > 0 && getActiveKickpointSum(member) >= maxKickpoints
        );
    }

    function crIsRoleWrong(current: any, expected: any): boolean {
        return isRoleWrong(current, expected, false);
    }

    async function enrichMembers(toEnrich: Player[]) {
        const missing = toEnrich.filter(
            (p) =>
                (!p.name || p.name.startsWith('#')) && !enrichedTags.has(p.tag),
        );

        if (missing.length === 0) return;

        missing.forEach((p) => enrichedTags.add(p.tag));

        const chunkSize = 5;
        for (let i = 0; i < missing.length; i += chunkSize) {
            const chunk = missing.slice(i, i + chunkSize);
            const results = await Promise.all(
                chunk.map(async (p) => {
                    try {
                        const encodedTag = encodeURIComponent(p.tag);
                        const res = await fetch(
                            `${apiBaseUrl}/api/cr/players/${encodedTag}`,
                            { credentials: 'include' },
                        );
                        if (res.ok) {
                            return { tag: p.tag, detailed: await res.json() };
                        }
                    } catch (e) {
                        console.error(`Failed to fetch info for ${p.tag}`, e);
                    }
                    return null;
                }),
            );

            const updates = results.filter(
                (r): r is { tag: string; detailed: any } => r !== null,
            );
            if (updates.length > 0) {
                members = members.map((m) => {
                    const update = updates.find((u) => u.tag === m.tag);
                    return update ? { ...m, ...update.detailed } : m;
                });
            }
        }
    }

    async function fetchClanData() {
        loading = true;
        try {
            const encodedTag = encodeURIComponent(clanTag);
            // Clan und Mitglieder gleichzeitig anfragen (vorher nacheinander, Lauf ui-gefuehl)
            const mitgliederAnfrage = fetch(
                `${apiBaseUrl}/api/cr/clans/${encodedTag}/members`,
                { credentials: 'include' },
            );
            mitgliederAnfrage.catch(() => {});
            const clanRes = await fetch(
                `${apiBaseUrl}/api/cr/clans/${encodedTag}`,
                { credentials: 'include' },
            );
            if (!clanRes.ok) throw new Error('Clan nicht gefunden');
            clan = await clanRes.json();

            // Nur fuer Angemeldete, und ein Fehlschlag darf die Seite nicht
            // kosten: die Mitgliederliste ist das Wesentliche, die Fuehrung
            // die Ergaenzung.
            if ($user) {
                fetch(`${apiBaseUrl}/api/cr/coleaders`, {
                    credentials: 'include',
                })
                    .then((r) => (r.ok ? r.json() : []))
                    .then((d) => {
                        crLeitung = Array.isArray(d) ? d : [];
                        crLeitung.sort((a, b) =>
                            (a.highestAccountName || '').localeCompare(
                                b.highestAccountName || '',
                            ),
                        );
                    })
                    .catch(() => {
                        crLeitung = [];
                    });
            }

            const membersRes = await mitgliederAnfrage;
            if (!membersRes.ok)
                throw new Error('Mitglieder konnten nicht geladen werden');
            const membersData = await membersRes.json();
            members = Array.isArray(membersData) ? membersData : [];

            // Sort members by role, then trophies
            members.sort((a, b) => {
                const rA = ROLE_ORDER[a.role] || 99;
                const rB = ROLE_ORDER[b.role] || 99;
                if (rA !== rB) return rA - rB;
                return (b.trophies || 0) - (a.trophies || 0);
            });

            enrichMembers(members);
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
                fetch(`${apiBaseUrl}/api/cr/players/${encodedTag}`, {
                    credentials: 'include',
                }),
                fetch(
                    `${apiBaseUrl}/api/cr/players/${encodedTag}/kickpoints/details`,
                    { credentials: 'include' },
                ),
                fetch(`${apiBaseUrl}/api/cr/players/${encodedTag}/identity`, {
                    credentials: 'include',
                }),
            ]);

            const detailedPlayer = res.ok ? await res.json() : {};
            const kickpoints = kpRes.ok ? await kpRes.json() : [];
            const identity = idRes.ok ? await idRes.json() : {};

            if (nr !== auswahlNr || !selectedPlayer) return;
            selectedPlayer = {
                ...player,
                ...detailedPlayer,
                ...identity,
                activeKickpoints: kickpoints,
            };
        } catch (e) {
            console.error('Failed to fetch player details:', e);
        } finally {
            if (nr === auswahlNr) playerDetailsLoading = false;
        }
    }

    function closePlayerDetails() {
        selectedPlayer = null;
    }

    $: if (clanTag) {
        fetchClanData();
    }

    $: sortedByDonations = [...members]
        .sort((a, b) => (b.donations || 0) - (a.donations || 0))
        .slice(0, 3);
    $: sortedByTrophies = [...members]
        .sort((a, b) => (b.trophies || 0) - (a.trophies || 0))
        .slice(0, 3);

    $: filteredMembers = members
        .filter((m) => m.in_supercell && !m.is_new && !m.isHidden) // Hide new & hidden members, keep dirty ones in main list.
        .filter((m) => passtZurSuche(m.name, m.tag, searchQuery));

    $: newMembers = members.filter((m) => m.is_new && !m.isHidden);
    $: leftMembers = members.filter((m) => m.is_left && !m.isHidden);
    $: changedMembers = members.filter((m) => m.is_dirty && !m.isHidden);
    $: hasDifferences =
        newMembers.length > 0 ||
        leftMembers.length > 0 ||
        changedMembers.length > 0;

    $: reihen = aufstellung(filteredMembers, 'cr');
    $: zurueckText = backPath === '/my-clans' ? 'Deine Clans' : backPath === '/admin/clans' ? 'Clan-Verwaltung' : 'Alle Clans';
    const zahl = (n: number | undefined | null) => (n ?? 0).toLocaleString('de-DE');
    $: kopfZahlen = clan
        ? [
              { wert: zahl(clan.clanScore), etikett: 'Clan-Punkte' },
              { wert: `${clan.members ?? 0}/50`, etikett: 'Mitglieder' },
              { wert: zahl(clan.clanWarTrophies), etikett: 'Kriegstrophäen' },
              { wert: zahl(clan.donationsPerWeek), etikett: 'Spenden pro Woche' },
          ]
        : [];
    $: kopfEck = clan
        ? [
              { etikett: 'Beitritt', wert: clan.type === 'inviteOnly' ? 'auf Einladung' : clan.type === 'open' ? 'offen' : 'geschlossen' },
              { etikett: 'Bedingung', wert: clan.requiredTrophies ? `ab ${zahl(clan.requiredTrophies)} Trophäen` : 'keine' },
              ...(clan.location?.name ? [{ etikett: 'Standort', wert: clan.location.name }] : []),
          ]
        : [];
</script>

<div class="kd-seite hm-seite">
    {#if loading}
        <!-- Platzhalter in der Form der Seite statt Kreisel (Lauf ui-gefuehl) -->
        <div class="skelett" role="status" aria-busy="true">
            <span class="nur-vorleser">Clan wird geladen …</span>
            <div class="kd-sk-kopf" aria-hidden="true">
                <span class="sk kd-sk-wimpel"></span>
                <span class="kd-sk-text">
                    <span class="sk kd-sk-name"></span>
                    <span class="sk kd-sk-tag"></span>
                    <span class="sk kd-sk-zeile"></span>
                    <span class="kd-sk-zahlen"><span class="sk"></span><span class="sk"></span><span class="sk"></span><span class="sk"></span></span>
                </span>
            </div>
        </div>
    {:else if error}
        <div class="kd-fehler">
            <h1 class="hm-titel mittel">Clan nicht erreichbar</h1>
            <p>{error}. Meist hilft es, es in ein paar Sekunden noch einmal zu versuchen.</p>
            <div class="kd-knoepfe">
                <button class="knopf zweit" on:click={fetchClanData}>Erneut versuchen</button>
                <button class="hm-link" on:click={zurueck}>Zurück zu {zurueckText}</button>
            </div>
        </div>
    {:else if clan}
        <ClansKopf
            typ="cr"
            wappen={getClanBadgeUrl(clan)}
            name={clan.name || clan.tag}
            tag={clan.tag}
            beschreibung={clan.description || ''}
            zurueck={zurueckText}
            onZurueck={zurueck}
            zahlen={kopfZahlen}
            eckdaten={kopfEck}
        />

        <div class="hm-reiter kd-reiter" role="tablist" aria-label="Bereiche">
            <button role="tab" aria-selected={reiter === 'mitglieder'} class:aktiv={reiter === 'mitglieder'} on:click={() => (reiter = 'mitglieder')}>Mitglieder <span class="kd-zaehl">{filteredMembers.length}</span></button>
            {#if hasDifferences}
                <button role="tab" aria-selected={reiter === 'status'} class:aktiv={reiter === 'status'} on:click={() => (reiter = 'status')}>Abweichungen <span class="kd-zaehl warn">{leftMembers.length + newMembers.length + changedMembers.length}</span></button>
            {/if}
            <button role="tab" aria-selected={reiter === 'top'} class:aktiv={reiter === 'top'} on:click={() => (reiter = 'top')}>Bestenliste</button>
            {#if clan.kickpointReasons && clan.kickpointReasons.length > 0}
                <button role="tab" aria-selected={reiter === 'regeln'} class:aktiv={reiter === 'regeln'} on:click={() => (reiter = 'regeln')}>Regelwerk</button>
            {/if}
            {#if crLeitung.length > 0}
                <button role="tab" aria-selected={reiter === 'leitung'} class:aktiv={reiter === 'leitung'} on:click={() => (reiter = 'leitung')}>Clanführung</button>
            {/if}
        </div>

        {#if reiter === 'status' && hasDifferences}
            <p class="kd-erklaerung">Abweichungen zwischen Discord (Bot) und dem Spiel.</p>
            {#if leftMembers.length > 0}
                <section class="kd-abschnitt">
                    <h2 class="kd-titel">Mitglied bei uns, im Spiel nicht im Clan <span class="kd-zaehl">{leftMembers.length}</span></h2>
                    <div class="kd-liste">
                        {#each leftMembers as m (m.tag)}
                            <button
                                class="kd-zeile"
                                class:mit-rolle={true}
                                on:click={() => selectPlayer(m)}
                            >
                                {#if m.arena}
                                    <img class="kd-bild" src={getArenaImageUrl(m.arena.id)} alt="" title="Arena {getArenaNum(m.arena.id)}" width="32" height="32" loading="lazy" on:error={hideOnError} />
                                {:else}
                                    <span class="kd-bild"></span>
                                {/if}
                                <span class="kd-wer">
                                    <span class="kd-name">
                                        {getPlayerName(m)}
                                        {#if m.userId}<span class="kd-verknuepft" title="Mit Discord verknüpft"><span class="nur-vorleser">, mit Discord verknüpft</span></span>{/if}
                                        {#if m.is_diff && m.upstream_name && m.upstream_name !== m.name}
                                            <span class="kd-alt" title="Name beim Bot">({m.upstream_name})</span>
                                        {/if}
                                    </span>
                                    <span class="mono">{m.tag}{#if m.expLevel}<span class="kd-lv">LV {m.expLevel}</span>{/if}</span>
                                    
                                </span>
                                <span class="kd-unter kd-rolle-spalte" class:kd-warnwort={crIsRoleWrong(m.role, m.upstream_role)}>
                                    {getRoleDisplay(m.role, 'cr')}{#if crIsRoleWrong(m.role, m.upstream_role)}, beim Bot {getRoleDisplay(m.upstream_role, 'cr')}{/if}
                                </span>
                                <span class="kd-wert">
                                    {#if hasKickpointAccess && getActiveKickpointCount(m) > 0}
                                        <span class:kd-kp={isAtKickpointLimit(m)} class:kd-leise={!isAtKickpointLimit(m)} title="Aktive Kickpunkte">{getActiveKickpointSum(m)}{#if clan?.maxKickpoints}/{clan.maxKickpoints}{/if} KP{#if isAtKickpointLimit(m)}<span class="nur-vorleser">, Grenze erreicht</span>{/if}</span>
                                    {/if}
                                    <span class="kd-troph">{(m.trophies || 0).toLocaleString('de-DE')}<span class="nur-vorleser"> Trophäen</span></span>
                                    <span class="kd-spenden" title="Gespendet / erhalten"><span aria-hidden="true">▲</span><span class="nur-vorleser">gespendet</span> {m.donations || 0} <span aria-hidden="true">▼</span><span class="nur-vorleser">erhalten</span> {m.donationsReceived || 0}</span>
                                </span>
                            </button>
                        {/each}
                    </div>
                </section>
            {/if}
            {#if newMembers.length > 0}
                <section class="kd-abschnitt">
                    <h2 class="kd-titel">Im Spiel im Clan, bei uns kein Mitglied <span class="kd-zaehl">{newMembers.length}</span></h2>
                    <div class="kd-liste">
                        {#each newMembers as m (m.tag)}
                            <button
                                class="kd-zeile"
                                class:mit-rolle={true}
                                on:click={() => selectPlayer(m)}
                            >
                                {#if m.arena}
                                    <img class="kd-bild" src={getArenaImageUrl(m.arena.id)} alt="" title="Arena {getArenaNum(m.arena.id)}" width="32" height="32" loading="lazy" on:error={hideOnError} />
                                {:else}
                                    <span class="kd-bild"></span>
                                {/if}
                                <span class="kd-wer">
                                    <span class="kd-name">
                                        {getPlayerName(m)}
                                        {#if m.userId}<span class="kd-verknuepft" title="Mit Discord verknüpft"><span class="nur-vorleser">, mit Discord verknüpft</span></span>{/if}
                                        {#if m.is_diff && m.upstream_name && m.upstream_name !== m.name}
                                            <span class="kd-alt" title="Name beim Bot">({m.upstream_name})</span>
                                        {/if}
                                    </span>
                                    <span class="mono">{m.tag}{#if m.expLevel}<span class="kd-lv">LV {m.expLevel}</span>{/if}</span>
                                    
                                </span>
                                <span class="kd-unter kd-rolle-spalte" class:kd-warnwort={crIsRoleWrong(m.role, m.upstream_role)}>
                                    {getRoleDisplay(m.role, 'cr')}{#if crIsRoleWrong(m.role, m.upstream_role)}, beim Bot {getRoleDisplay(m.upstream_role, 'cr')}{/if}
                                </span>
                                <span class="kd-wert">
                                    {#if hasKickpointAccess && getActiveKickpointCount(m) > 0}
                                        <span class:kd-kp={isAtKickpointLimit(m)} class:kd-leise={!isAtKickpointLimit(m)} title="Aktive Kickpunkte">{getActiveKickpointSum(m)}{#if clan?.maxKickpoints}/{clan.maxKickpoints}{/if} KP{#if isAtKickpointLimit(m)}<span class="nur-vorleser">, Grenze erreicht</span>{/if}</span>
                                    {/if}
                                    <span class="kd-troph">{(m.trophies || 0).toLocaleString('de-DE')}<span class="nur-vorleser"> Trophäen</span></span>
                                    <span class="kd-spenden" title="Gespendet / erhalten"><span aria-hidden="true">▲</span><span class="nur-vorleser">gespendet</span> {m.donations || 0} <span aria-hidden="true">▼</span><span class="nur-vorleser">erhalten</span> {m.donationsReceived || 0}</span>
                                </span>
                            </button>
                        {/each}
                    </div>
                </section>
            {/if}
            {#if changedMembers.length > 0}
                <section class="kd-abschnitt">
                    <h2 class="kd-titel">Im Clan, aber Rolle oder Daten weichen ab <span class="kd-zaehl">{changedMembers.length}</span></h2>
                    <div class="kd-liste">
                        {#each changedMembers as m (m.tag)}
                            <button
                                class="kd-zeile"
                                class:mit-rolle={true}
                                on:click={() => selectPlayer(m)}
                            >
                                {#if m.arena}
                                    <img class="kd-bild" src={getArenaImageUrl(m.arena.id)} alt="" title="Arena {getArenaNum(m.arena.id)}" width="32" height="32" loading="lazy" on:error={hideOnError} />
                                {:else}
                                    <span class="kd-bild"></span>
                                {/if}
                                <span class="kd-wer">
                                    <span class="kd-name">
                                        {getPlayerName(m)}
                                        {#if m.userId}<span class="kd-verknuepft" title="Mit Discord verknüpft"><span class="nur-vorleser">, mit Discord verknüpft</span></span>{/if}
                                        {#if m.is_diff && m.upstream_name && m.upstream_name !== m.name}
                                            <span class="kd-alt" title="Name beim Bot">({m.upstream_name})</span>
                                        {/if}
                                    </span>
                                    <span class="mono">{m.tag}{#if m.expLevel}<span class="kd-lv">LV {m.expLevel}</span>{/if}</span>
                                    {#if m.name !== m.upstream_name && m.upstream_name}
                                        <span class="kd-aenderungen"><span><span class="kd-leise">Name</span> <b>{m.name}</b> <s class="kd-leise">{m.upstream_name}</s></span></span>
                                    {/if}
                                    {#if m.upstream_expLevel && String(m.expLevel) !== String(m.upstream_expLevel)}
                                        <span class="kd-aenderungen"><span><span class="kd-leise">Level</span> <b>{m.expLevel}</b> <s class="kd-leise">{m.upstream_expLevel}</s></span></span>
                                    {/if}
                                </span>
                                <span class="kd-unter kd-rolle-spalte" class:kd-warnwort={crIsRoleWrong(m.role, m.upstream_role)}>
                                    {getRoleDisplay(m.role, 'cr')}{#if crIsRoleWrong(m.role, m.upstream_role)}, beim Bot {getRoleDisplay(m.upstream_role, 'cr')}{/if}
                                </span>
                                <span class="kd-wert">
                                    {#if hasKickpointAccess && getActiveKickpointCount(m) > 0}
                                        <span class:kd-kp={isAtKickpointLimit(m)} class:kd-leise={!isAtKickpointLimit(m)} title="Aktive Kickpunkte">{getActiveKickpointSum(m)}{#if clan?.maxKickpoints}/{clan.maxKickpoints}{/if} KP{#if isAtKickpointLimit(m)}<span class="nur-vorleser">, Grenze erreicht</span>{/if}</span>
                                    {/if}
                                    <span class="kd-troph">{(m.trophies || 0).toLocaleString('de-DE')}<span class="nur-vorleser"> Trophäen</span></span>
                                    <span class="kd-spenden" title="Gespendet / erhalten"><span aria-hidden="true">▲</span><span class="nur-vorleser">gespendet</span> {m.donations || 0} <span aria-hidden="true">▼</span><span class="nur-vorleser">erhalten</span> {m.donationsReceived || 0}</span>
                                </span>
                            </button>
                        {/each}
                    </div>
                </section>
            {/if}
        {:else if reiter === 'top'}
            <div class="kd-zwei">
                <section>
                    <h2 class="kd-titel">Meiste Trophäen</h2>
                    <div class="kd-liste">
                        {#each sortedByTrophies as player, i}
                            <button class="kd-paar" on:click={() => selectPlayer(player)}>
                                <span><span class="kd-platz">{i + 1}.</span> {player.name}</span>
                                <span class="kd-zahl">{(player.trophies || 0).toLocaleString('de-DE')}</span>
                            </button>
                        {:else}
                            <p class="kd-hinweis">Noch keine Mitglieder geladen.</p>
                        {/each}
                    </div>
                </section>
                <section>
                    <h2 class="kd-titel">Meiste Spenden</h2>
                    <div class="kd-liste">
                        {#each sortedByDonations as player, i}
                            <button class="kd-paar" on:click={() => selectPlayer(player)}>
                                <span><span class="kd-platz">{i + 1}.</span> {player.name}</span>
                                <span class="kd-zahl">{(player.donations || 0).toLocaleString('de-DE')}</span>
                            </button>
                        {:else}
                            <p class="kd-hinweis">Noch keine Mitglieder geladen.</p>
                        {/each}
                    </div>
                </section>
            </div>
        {:else if reiter === 'regeln' && clan.kickpointReasons && clan.kickpointReasons.length > 0}
            <section class="kd-abschnitt kd-schmal">
                {#if clan.maxKickpoints || clan.kickpointsExpireAfterDays}
                    <dl class="kd-eckzahlen">
                        {#if clan.maxKickpoints}
                            <div><dd>{clan.maxKickpoints}</dd><dt>Grenze</dt></div>
                        {/if}
                        {#if clan.kickpointsExpireAfterDays}
                            <div><dd>{clan.kickpointsExpireAfterDays} Tage</dd><dt>Verfall nach</dt></div>
                        {/if}
                    </dl>
                {/if}
                <div class="kd-liste">
                    {#each [...clan.kickpointReasons].sort((a, b) => b.amount - a.amount) as reason}
                        <div class="kd-paar">
                            <span>{reason.name}</span>
                            <span class="kd-zahl">+{reason.amount}</span>
                        </div>
                    {/each}
                </div>
            </section>
        {:else if reiter === 'leitung' && crLeitung.length > 0}
            <section class="kd-abschnitt kd-schmal">
                <p class="kd-erklaerung">
                    Gilt für alle CR-Clans gemeinsam, aus den Discord-Rollen und nicht aus dieser Mitgliederliste. Genannt ist je Person ihr höchster Account.
                </p>
                <div class="kd-liste">
                    {#each crLeitung as l (l.userId)}
                        <div class="kd-paar">
                            <span>{l.highestAccountName || 'Unbekannt'}</span>
                            <span class="mono">{l.highestAccountTag}</span>
                        </div>
                    {/each}
                </div>
            </section>
        {:else}
            <div class="kd-werkzeug">
                <label class="kd-suche">
                    Mitglieder suchen
                    <input type="search" placeholder="Name oder Tag, z. B. #2PQ…" autocomplete="off" bind:value={searchQuery} />
                </label>
                <p class="kd-treffer">{#if searchQuery.trim()}{filteredMembers.length} von {clan.members ?? 0} Mitgliedern{:else}{filteredMembers.length} Mitglieder in der Aufstellung{/if}</p>
            </div>
            {#if filteredMembers.length === 0}
                {#if searchQuery.trim()}
                    <p class="kd-hinweis">Niemand passt zu „{searchQuery.trim()}“. Name oder Tag (mit oder ohne #) genügen, auch Teile davon.</p>
                {:else}
                    <p class="kd-hinweis">In diesem Clan ist gerade niemand eingetragen.</p>
                {/if}
            {:else}
                {#each reihen as r (r.rang)}
                    <section class="kd-reihe" aria-labelledby="kd-r-{r.rang}">
                        <h2 class="kd-rang" id="kd-r-{r.rang}"><span class="hm-gravur">{r.titel}</span> <span class="kd-zaehl">{r.liste.length}</span></h2>
                        <div class="kd-spalten" class:eine={r.liste.length < 4}>
                            {#each r.liste as m (m.tag)}
                            <button
                                class="kd-zeile"
                                class:mit-rolle={false}
                                on:click={() => selectPlayer(m)}
                            >
                                {#if m.arena}
                                    <img class="kd-bild" src={getArenaImageUrl(m.arena.id)} alt="" title="Arena {getArenaNum(m.arena.id)}" width="32" height="32" loading="lazy" on:error={hideOnError} />
                                {:else}
                                    <span class="kd-bild"></span>
                                {/if}
                                <span class="kd-wer">
                                    <span class="kd-name">
                                        {getPlayerName(m)}
                                        {#if m.userId}<span class="kd-verknuepft" title="Mit Discord verknüpft"><span class="nur-vorleser">, mit Discord verknüpft</span></span>{/if}
                                        {#if m.is_diff && m.upstream_name && m.upstream_name !== m.name}
                                            <span class="kd-alt" title="Name beim Bot">({m.upstream_name})</span>
                                        {/if}
                                    </span>
                                    <span class="mono">{m.tag}{#if m.expLevel}<span class="kd-lv">LV {m.expLevel}</span>{/if}</span>
                                    {#if crIsRoleWrong(m.role, m.upstream_role)}
                                        <span class="kd-warnwort">Rolle beim Bot: {getRoleDisplay(m.upstream_role, 'cr')}</span>
                                    {/if}
                                </span>
                                
                                <span class="kd-wert">
                                    {#if hasKickpointAccess && getActiveKickpointCount(m) > 0}
                                        <span class:kd-kp={isAtKickpointLimit(m)} class:kd-leise={!isAtKickpointLimit(m)} title="Aktive Kickpunkte">{getActiveKickpointSum(m)}{#if clan?.maxKickpoints}/{clan.maxKickpoints}{/if} KP{#if isAtKickpointLimit(m)}<span class="nur-vorleser">, Grenze erreicht</span>{/if}</span>
                                    {/if}
                                    <span class="kd-troph">{(m.trophies || 0).toLocaleString('de-DE')}<span class="nur-vorleser"> Trophäen</span></span>
                                    <span class="kd-spenden" title="Gespendet / erhalten"><span aria-hidden="true">▲</span><span class="nur-vorleser">gespendet</span> {m.donations || 0} <span aria-hidden="true">▼</span><span class="nur-vorleser">erhalten</span> {m.donationsReceived || 0}</span>
                                </span>
                            </button>
                            {/each}
                        </div>
                    </section>
                {/each}
            {/if}
        {/if}
    {/if}

    <PlayerDetailModal
        isOpen={!!selectedPlayer}
        laedt={playerDetailsLoading}
        player={selectedPlayer}
        gameType="cr"
        {theme}
        onClose={closePlayerDetails}
        {hasKickpointAccess}
        isAdmin={$user?.is_admin}
        onNavigateToProfile={(userId) =>
            dispatch('navigate', `profile/${userId}`)}
    />
</div>

<style>
    /* Clash Royale: rechts Trophäen, darunter leise die Spenden (gespendet / erhalten) */
    .kd-wert {
        display: grid;
        justify-items: end;
        line-height: 1.3;
    }
    .kd-troph {
        font-weight: 700;
    }
    .kd-spenden {
        color: var(--leise);
    }
    .kd-lv {
        margin-left: 12px;
        font-family: Vollkorn, serif;
        font-size: 1rem;
        font-variant-numeric: tabular-nums;
    }
</style>
