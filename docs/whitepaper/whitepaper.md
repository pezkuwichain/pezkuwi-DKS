# PezkuwiChain

*A state that runs as software*

**Whitepaper v6.1 — Testnet Edition**
Dijital Kurdistan Tech Institute

*This is a design document, and the system it describes has no genesis yet. The runtime is
written, its invariants are held by gates that run in continuous integration, and the chain
will be launched from the code at the commit that produces it. §10.1 lists the gaps without
softening — what was built, what was decided, and the one thing this design deliberately
does not do.*

*A closed simulation of this design ran with an invited group of testers from the third
quarter of 2025 onward. It is private, it is not this chain, and it is shut down on the day
this chain reaches genesis; until then it serves only the testers who use it. The public
testnet is Zagros. Nothing in this document rests on the closed simulation.*

---

## Abstract

PezkuwiChain is a sovereign public blockchain built to carry the functions of a state:
a citizen register, elected institutions, a treasury, a currency, and courts. It is not a
company issuing a token. Its constitution is its runtime, its statute book is its pallet
set, and its separation of powers is enforced by the type system rather than by promise.

Two properties distinguish it. First, **there are two electorates and they are deliberately
different.** Matters of the state — citizenship, offices, the register — are decided by
counting citizens, one person one vote, on a chain where a token balance buys no vote — the
deposits that make a proposal or a candidacy serious are reserved in HEZ, and reserved is not
spent. Matters of the network's administration — staking, leases, auctions, the treasury of
last resort — are decided by stake. Neither electorate votes in the other's ballot.

They are not equals. The civil layer holds the only door into the consensus layer's root,
and the reverse door does not exist: no referendum of holders, and no collective, can reach
the register.

Second, **money and the authority to move it live on different chains.** Every fund sits on
the Asset Hub. The relay holds no fund of its own — only the escrow mirroring what the Asset
Hub carries, and the founder's allocation, which is property rather than a fund. Each chain
holds the escrow for what it does not hold, so the two mirror each other: the relay's escrow
stands behind the Asset Hub's pots, and the Asset Hub's stands behind the relay's share. Every authority to draw from it sits on the People chain. A payment is a
cross-chain message from an office to a fund, and the fund's own configuration names the
one chain it will listen to. An officeholder cannot reach the money by holding a key; they
reach it by holding an office, and the office is an entry in a register that citizens elect.

This document describes the system as it is written, and every figure in it is read from the
source. Where a figure here and the code disagree, the code is correct and this document is
the defect.

---

## 1. Why a state, and not a platform

Most chains are platforms looking for applications. PezkuwiChain begins from the opposite
end: a nation without a state apparatus, and a question about which parts of one can be
built from software.

Some cannot. A blockchain does not hold territory, and it does not enforce a judgment with
anything but the consent of those who run it. What it can do is hold a register that nobody
can quietly edit, run an election whose count is reproducible by anyone, and hold a treasury
whose every movement carries the name of the office that authorised it. Those three — the
register, the ballot, and the ledger — are what a state must get right before anything else,
and they are precisely what software is good at.

So the design is narrow on purpose. PezkuwiChain does not attempt to be a world computer. It
attempts to be a **civil service that cannot be captured by whoever holds the most coins**,
and it spends its architecture on that single problem.

### 1.1 The stateless advantage

A nation building institutions for the first time inherits no legacy system to migrate, no
ministry to placate, and no incumbent to compensate. What is a disadvantage in every other
respect is, here, a clean slate. Rules that established states must retrofit — a register
that cannot be forged, an election whose count is public arithmetic, a budget that cannot
be moved without a named authority — can be written into the foundation rather than bolted
on afterwards.

---

## 2. Architecture

PezkuwiChain is a relay chain with system chains attached to it. The relay provides shared
security and finality; each system chain carries one function of the state and nothing else.
This is not a scaling decision. It is a **separation-of-powers decision expressed as
topology**: the chain that holds the register is not the chain that holds the money, and
neither is the chain that produces blocks.

| Chain | Id | Carries |
|---|---|---|
| **Pezkuwichain** (relay) | — | Consensus, finality, the validator session, cross-chain routing, and the HEZ escrow |
| **Asset Hub** | 1000 | Every fund. HEZ, PEZ, wHEZ and wUSDT. Staking and validator elections. |
| **People** | 1004 | The citizen register, every office, the courts, trust, and the validator pool |
| **Bridge Hub** | 1002 | Bridges to other consensus systems, including Ethereum |
| **Coretime** | 1005 | Blockspace allocation |

**Five chains are specified; three of them run from the first block — the relay and two
teyrchains.** The relay schedules
exactly two cores at genesis, one for the Asset Hub and one for People — the two chains a
state cannot run without. Bridge Hub and Coretime are written and will be seated when there
is traffic for them to carry; every figure in this document about those two describes a
specification rather than a running chain.

HEZ is native on all three running chains and moves between them by teleport, against the
escrow each chain holds for what lives elsewhere. A teleport is only allowed to release what
the escrow on the receiving side covers, so a chain can never mint back more than left it. Two wrapped assets also live on the Asset Hub and are not part of
that mechanism: **wHEZ** (asset 2) is HEZ wrapped one-for-one so that it can be traded by
pallets that handle assets rather than the native balance, and **wUSDT** (asset 1000) is the
custodial bridge's representation of USDT. Neither is a second HEZ, and neither is minted by
a teleport. wHEZ is owned by the wrapper's keyless account, so no key holds its issuer or admin
role and none can mint it without HEZ behind it.

### 2.1 The one door into the relay's root

The relay chain has no `root` governance track. There is no referendum that can dispatch as
root, and no collective that can. Root arrives from exactly one place: a message from the
People chain, carried as `OriginKind::Superuser`, converted by a single origin converter
that matches that chain's identifier and nothing else.

This is the constitutional core of the design, and it is eleven lines of code. The consensus
layer is subordinate to the civil layer, structurally, and no amount of stake on the relay
can reverse the direction.

**What root can do, stated plainly.** Root in this system is not an office; it is a seat, and
two things sit in it. One is the People chain's own referendum, on the twenty-eight-day track,
counted by citizens. The other is a sudo key held for the founding period, and it lives on the
relay rather than on the People chain, which has no sudo key of its own.

That distinction is the whole of what follows, so it is stated before the powers are. Until it
retires the key is absolute over everything the relay governs — the code of every chain
included, which is the largest power in the system and is admitted here rather than softened.
It is not absolute over the register. Citizenship, the offices and the two houses can be written
only from the People chain itself, by a call signed there, and every message carrying such a
call from another chain is refused before its sender is even examined. The key cannot revoke a
citizenship, seat a member or grant an office, and no amount of sudo changes that: the refusal
reads the call, not the caller.

The reason is that the register is the electorate. A body that can add or remove citizens does
not need to win an election, and the relay's own governance weighs tokens where this chain
counts heads — so a token majority upstairs must not be able to decide who is a person
downstairs. What remains for the founding period is narrower and named: the interim state the
People chain's genesis seats in its first block, each member from a wallet named before launch —
the President (`Tiki::Serok`), the cabinet, the house and its Speaker, and the court. Where
genesis leaves the house empty, that President can seat it once. Its authority ends with the
founding period, and one thing ends that:
the register reaching a hundred thousand citizens. That day the elections that replace the
founding President and house open on their own. Until then they sit, however long it takes, and
neither a date nor any setting the founding government controls brings that day forward.

**When it retires is a measurement, not a date.** The referendum seat is only occupied once
the register can actually fill it: the support floor in §3.1 means a question needs two
thousand citizens voting aye, and a roll that cannot produce them has a civil path in name
only. Retiring the key before then would not hand authority to the people — it would leave the
chain with no working authority at all. So the key goes when three things are true together:
the chain has been proved end to end on the test network, the roll can carry the floor, and a
referendum has actually decided something under it. The third is the one that is easy to skip
and the one that matters: an authority that has never been exercised is not known to work.

Root can upgrade a runtime, and a runtime is where every rule in this document lives —
including the origin filters that make the funds refuse. So every claim below of the form
*"X cannot reach this money"* means **"X cannot reach it short of a runtime upgrade."** There
is no formulation that would make it stronger, and a document that implied one would be
describing a different kind of machine.

What protects the invariants is therefore not impossibility. It is that the only path runs
through an upgrade; that an upgrade is a constitutional amendment rather than an
administrative act; and that the path is slow, public, and counted by people rather than by
holdings. Two things are deliberately kept off even that path: the register's own admission
rules, which no root arm administers (§3.1), and PEZ's supply, which a call filter refuses
over any cross-chain message whatever origin it carries (§8.2).

---

## 3. Two electorates

The most consequential decision in this system is that **the franchise is split**, and the
two halves count differently.

### 3.1 The People chain — one citizen, one vote

Referenda on the People chain are tallied by a citizen count. Support is measured as *ayes
divided by the entire citizen roll*, not by tokens, and approval as ayes over ayes-plus-nays.
The roll is the number of citizens in the register. A wallet holding a billion HEZ has
exactly the weight of a wallet holding none: one, if it belongs to a citizen, and zero if it
does not.

**Support is measured against the roll, or against a hundred thousand, whichever is larger.**
The support thresholds below fall to two percent, and two percent of a young register is a
handful of people — the curves are written for a state with millions on the roll, and applied
to a few hundred they would let a couple of dozen citizens amend the constitution. So the
denominator has a floor. Below it a question is not cheap to carry; it is refused, in the same
way a stratum with too few members is refused a seat in §7.2. The floor is not a quorum a
referendum has to assemble on top of its own rules — it is the same rule, honestly denominated.

**And the roll can fall as well as rise.** A denominator that only grows has the same end as
a captured one: every lost key, every death and everybody who registered once and never came
back would stay in it for good, so the share a question needs would climb for ever while the
people who could supply it did not. A citizen who has taken no part in anything for two years
stops counting towards it. Nothing is taken away — the citizenship, the standing and the vote
all remain, and casting one puts them back in the count in the same block — and anybody may
mark a silence that the chain can already see, because a body that chose whose absence counted
could shrink the electorate before a vote it cared about.

Two things follow. Nothing can pass before the roll reaches two thousand, because a question
needs two thousand ayes and there is nobody else to cast them — and that is a necessary size
rather than a sufficient one, since two thousand citizens must actually vote aye, not merely
exist. And the floor **retires itself**:
once the register is larger than a hundred thousand the denominator is the roll again, and the
rule has no further effect for the rest of the chain's life.

Five tracks exist, each dispatching a different authority:

| Track | Decision period | Confirms | For |
|---|---|---|---|
| `root` | 28 days | 24 h | Anything on this chain except the register's own rules |
| `welati_election` | 14 days | 12 h | Electoral machinery |
| `welati_admin` | 7 days | 3 h | Routine administration |
| `citizenship_admin` | 14 days | 6 h | The register's own administration |
| `qeyd_rules` | **90 days** | 7 days | The rules governing the register itself |

**Voting costs nothing.** Answering a referendum, casting a ballot and endorsing a candidacy
are free exactly when the chain will accept them — the fee is skipped in the runtime rather than
refunded — because a franchise that costs money is not one this document can claim. The same
check decides both the exemption and the call, so a repeat, an ineligible voter or a closed poll
pays, which is what stops a free call being a free way to fill a block.

The last one is the notable entry. The parameters that decide who may vouch for a new
citizen, how much a vouch is worth to the voucher's standing, and what suspends the right to
vouch, are held
in a parameter store whose only administrator is a referendum on the ninety-day track. Not
root. Not the court. Not the president. Changing the rules of admission takes three months
of deliberation by the people already admitted, and there is no faster path.

That exclusion is literal: the twenty-eight-day root track is an arm of nothing in this
store, and neither is the relay. An optional slow path is a fast path — nobody takes the long
road when the short one arrives at the same place — so the short road was not built. The
escape hatch is the one named in §2.1 and no other: a runtime upgrade can change the
defaults, and changing them is what amending a constitution ought to feel like.

### 3.2 The relay chain — stake, with conviction

The relay uses conviction voting over HEZ. Turnout is measured against votable issuance,
which deliberately excludes the escrow account holding the Asset Hub's mirror of the supply —
180 million HEZ that exists on both sides of a teleport and must not be counted twice. The
Asset Hub excludes its own escrow the same way, for the same reason: no key can vote it, and
counting a tenth of the supply that nobody can move would quietly raise the bar on every
referendum held there.

Seven tracks exist for network matters: whitelisted upgrades, staking administration, lease
and auction administration, general administration, and the two cancellation tracks. There is
no track for root, because root is not the relay's to give.

### 3.3 The citizens' initiative

Citizens may open a referendum without any office's involvement. One percent of the roll,
recomputed live against the current register, backing a proposal within fourteen days, opens
it on the track it names. The deposit is ten HEZ and the cooldown is thirty days.

---

## 4. Citizenship

Citizenship is a non-transferable NFT in collection zero. Holding it is what makes an account
a *welatî*, and every office, every vote, and every trust score is downstream of it.

Admission has three steps and no gatekeeper — nobody sits between an applicant and the
register whose approval must be sought:

1. **Apply.** The applicant reserves a one-HEZ deposit and registers an identity hash. The
   hash is globally unique and is claimed at application time, so two applications cannot
   describe the same person.
2. **Vouch.** An existing citizen, past a short waiting period of their own, approves the
   referral. There is no quota: a citizen may vouch for everyone they know, and the referral
   score stops rising at fifty, so mass vouching buys no extra standing. Vouching is not free
   of consequence: a voucher whose referrals are revoked three or more times, and whose revoked
   share reaches twenty percent, is suspended until the court restores what it revoked.
3. **Confirm.** The applicant confirms, the NFT is minted, and the roll increases by one.

Three hands do touch the register, and all three are named rather than implied. If nobody vouches
within ninety days, the **founding account** may admit the applicant and becomes their
referrer of record — the fallback exists so that having no connections is not a permanent
bar, and admissions made this way are stored apart from ordinary vouches, so standing in for
somebody is never counted as having chosen them. And the **court**, as the register
authority, can revoke a citizenship or a vouch after the fact. The **Prime Minister** may
confer honorary citizenship, without a vouch, on an account the register has no record of; it
cannot be used on an account the court has revoked or one whose application is in progress, so
it can neither undo the court nor overtake an applicant. None of the three administers
admission: the founding account cannot refuse, the court cannot admit, and the Prime Minister
admits only those the register has never judged.

**An application nobody finishes expires.** Four fallback periods after it was made — 360
days at launch — anyone may remove an application still waiting for a vouch or for the
applicant's own confirmation. The deposit goes back to the applicant, the identity hash is
freed, and they may apply again the next day; nothing is decided about them. A vouched
application also stays ninety days past the vouch, so a late vouch is never expired before the
applicant can confirm. It exists because
the trust sweep walks every record in the register each period, citizen or not, and at forty
million an abandoned application is a cost paid for ever. It does not stop somebody filling the
register with applications — they can reapply — and it is not meant to: the one-HEZ deposit,
locked for as long as each application lives, is what prices that. A revoked citizenship is not
an application and does not expire, because the court's restoration needs it.

**What the identity hash does and does not prove.** Uniqueness of the hash stops the same
document being registered twice. It does not stop one person registering twice with two
documents, and this system claims no proof of personhood. The defence against a manufactured
population is the vouching chain and its cost: a fabricated citizen needs an existing citizen
to stand for them, every vouch is traceable to whoever signed it, and a voucher whose
referrals are revoked loses the right to vouch at all. That is accountability rather than impossibility, and it is
priced accordingly — a hostile register-stuffer must either buy citizens who have something
to lose or burn their own standing at three revocations. We state the bound rather than
overclaim the mechanism: the register is as honest as the citizens who fill it, which is a
weaker guarantee than cryptography and a stronger one than an administrator's judgement.

**Losing the key.** A citizenship NFT is non-transferable and its identity hash is claimed
for good, so an applicant who loses their key cannot simply register again — the hash would
collide with the one they already own. The remedy is judicial rather than automatic: the
court, sitting as the register authority at two thirds, may reissue a citizenship to a new
account. It is deliberately not a self-service path. A recovery anybody can invoke is a theft
mechanism wearing a helpful name, and the register is the one asset in this system with no
market price and no way to be made whole after the fact.

The old account is retired for good. It can be neither reissued again nor reissued *to*, which
is what stops a chain of accounts being used to launder standing through a series of court
orders. It stays on the record as superseded rather than being erased: history keeps the name it
was written under, and only what a person is owed or answerable for follows them forward.

---

## 5. The institutions

Every office in PezkuwiChain is a *tiki* — an entry in the register attached to an account.
Fifty-six exist. What matters is not the list but the four ways a tiki is obtained:
**automatic** (citizenship itself), **elected**, **earned** (by contribution, at published
thresholds), and **appointed**. An office may never be granted by the same route that grants
a community badge, and the code refuses it.

One earned title has a second, narrower door. *Rewsenbîr* (scholar) is earned through five
completed courses and published points, and that path needs graduated teachers to ratify
courses — which a new state does not have. Until it does, a Rewsenbîr may also be appointed:
the Minister of Education nominates, the President approves, the Parliament confirms, and no
more than a hundred are ever appointed this way over the life of the chain. A name the
President nominates himself goes straight to the Parliament, so his own signature is never
the second one. The appointed title carries the same standing as the earned one.

### 5.1 Serok — the President

One seat, four years, elected by every citizen. To stand, a candidate needs an approved
identity, a trust score of at least 250, a hundred-HEZ deposit, and endorsements from citizens with
a trust score of at least 40 — a thousand of them once the register is grown, and the same
*share* of a smaller one before that. Written flat, a thousand was half the population of a
young roll, each endorser needing standing that comes mostly from education nobody could have
earned yet; the first election would have been winnable only from inside whatever circle could
hand out the rest. The threshold now scales with the register up to the figure named here and
never past it, with a floor so that a candidacy in a small country still costs somebody else's
reputation. Each endorser counts once, and a candidate may not endorse themselves. Nobody may
serve more than two consecutive terms.

The election requires fifty percent turnout — waived only after one failed attempt, so that
a boycott delays rather than vetoes. A candidate wins outright with more than half the valid
votes; otherwise the top two go to a runoff whose campaign is one third the length.
If only one candidate is still on the register when the votes are counted, that candidate is
elected: a runoff needs two.

### 5.2 Meclis — the Parliament

Two hundred and one seats, four years, elected across ten districts. A candidate needs a
trust score of at least 100 and a hundred endorsements, and the election requires forty
percent turnout.

**The first elected parliament sits for half a term.** This is deliberate: it staggers the
legislature against the presidency permanently, so that no single election ever renews the
whole state at once.

**It is seated rather than elected, and by genesis rather than by root.** Standing for a seat
needs a trust score, trust needs stake and history, and on the first day nobody has either — so
the first house cannot be elected into existence. The chain's genesis seats it in the first
block, with its roll and its collective, beside the founding President and cabinet. That is not
a convenience: the register is closed to messages from other chains, so no external root can
reach it, and the chain's own root track needs the very electorate the register has yet to
record. If genesis names no house, the holder of `Tiki::Serok` can seat one exactly once, during
the founding period only. Either way the seats carry no term: the founding house sits until the register reaches a hundred thousand
citizens, and the first real election opens that day on its own. A deadline would have forced
that election on a register of a few thousand, two hundred and one representatives chosen by
almost nobody.

**A member may have ten proposals open at once.** Opening a proposal is free for whoever may
open one, so free and unbounded would let one member write permanent records for as long as
they cared to sign. A proposal counts until it is finalized, which anyone may do once it has
passed or its vote has closed. Once finalized, anyone may clear its votes and then the proposal
itself, in bounded calls; the outcome stays in the chain's events and, for a budget, in the
approved figure. A proposal a presale release still depends on is kept until the release is paid
or cancelled.

### 5.3 Serokê Meclisê — the Speaker

Elected, but only from among sitting members of parliament, and requiring a trust score of
at least 200. The Speaker holds no term of their own — the office is vacated whenever a new
house is seated, because a speaker without a house is not a speaker.

The founding house cannot hold that election, so genesis may seat a founding Speaker from among
its members. Like the founding President, the founding Speaker needs no term, and only for as
long as the founding house sits: the chair is vacated with that house when the first elected one
is counted, and the elected house then fills it.

**An office that falls empty does not wait for the calendar.** A vacancy opens its election at
once rather than at the end of a term nobody is serving, and that holds for the bodies as well
as for the single-holder offices: a house that lost every seat cannot vote itself back, and an
elected seat on the court has no other route to being refilled — the President fills an
appointed vacancy the moment one opens, but the elected six are the house's to seat. A judge the President appointed does not stand for one of them; one the house elected may stand again. In the
meantime the Speaker acts for an absent President, which is the ordinary rule: the presiding
officer of the elected house, chosen by that house, and already in the country's confidence.

The two elected offices one person holds fall empty on silence exactly as the court's seats do
(§5.4). A President or a Speaker who has died or lost a key would otherwise hold the office to
the end of the term — four years in which the Speaker never acts, because nothing ever reads
the presidency as empty. So each owes one signature every hundred and eighty days; it decides
nothing and is not a vote, and anyone may declare the office empty once it is missed. The
by-election and the acting presidency above then follow on their own.

**A by-election fills the term that is running; it does not start one.** Whoever wins an
office that fell empty mid-term serves out what is left of it, and the election the calendar
calls comes when it would have come. Otherwise each vacancy would add a whole term to the
mandate, and a presidency vacated in its first year would not face the country again until
its eighth.

### 5.4 Dîwan — the Constitutional Court

Eleven seats, seventeen years — the longest term in the system, and longer than any body that
appoints to it.

**Six are elected by the Parliament and five are appointed by the President.** Neither can
seat a majority. The split is not written as "five"; it is derived, as *total minus elected*,
so that changing the size of the court cannot silently change the balance between the two
powers that fill it.

Elected members need a trust score of at least 275. Appointed members must already hold one
of fourteen qualifying professional tikis — jurist, judge, prosecutor, engineer, cyber-security
specialist, network operator, economist, accountant, planner, electoral officer, statistician,
auditor, scholar, or cultural custodian. A president may choose only from people the
register already recognises as qualified. That is a record, not an independent check: most of
these tikis are themselves granted by the executive, scholar included, so the requirement
names the competence a seat needs rather than putting it beyond the President's reach.

**The founding court is interim on the house's side only.** Genesis may seat both halves. The
elected half it seats sits until the first elected house holds the court's election, which opens
on its own as soon as such a house sits; that election replaces the whole half, as every court
election does. The President's half is seated as any appointed seat is, qualification and
seventeen years included.

**There is no call to dismiss a member of the court.** The absence is the point: a court
that can be removed by the powers it rules on is not a court, and seventeen years is longer than
any body that appoints to it precisely so that no single alignment outlives it.

**The seats are not staggered, and that is a choice rather than an omission.** A staggered
bench is harder for one election to capture, and giving that up is a real cost — but a
staggered court is one whose seats are always about to fall vacant, so its members always sit
in front of the body that will next fill them. This court is meant to be eleven people the
nation already follows, seated once, irremovable, owing nothing to whoever seated them; a
rolling appointment would let the calendar back in exactly what the missing dismissal call
keeps out. The capture worry is answered by arithmetic instead: taking all eleven needs the
house *and* the presidency in one moment, and both run for four years against the court's
seventeen — so the alignment that seated it faces the electorate four times before a single seat turns over.

**Dismissal and vacancy are different questions, and only the first is closed.** Death, a lost
key, and permanent silence are not misconduct, but they subtract from the same two-thirds a
decision needs; four silent seats out of eleven make that threshold unreachable for good, and
every authority the court carries — the register, the validator pool, and the fast upgrade
path in §10.1 — freezes with it. So the court's seats are vacated on measured inactivity, and
the duty that goes with a seat is one signature every hundred and eighty days. It decides
nothing — a check-in is not a vote and says nothing about how a member would rule — because a
duty that required agreeing with anybody would make the court answer to whoever set the test.
Anyone may then vacate a seat that has missed it; the condition is arithmetic that anybody can
check for themselves, and no body is given the power to choose whose absence counts, because
every body that could hold it is one the court exists to rule on.

Vacating is itself the repair: two thirds is counted over the members who sit, so a bench of
nine needs six rather than eight, and the court resumes the moment the silent seats leave it.
Under that count sits a floor: a ruling needs six ayes, the majority of the eleven, however few
sit. A bench of one is not a court, and the President's five cannot rule without a judge the
house elected, while the house's six can; a bench of five or fewer rules nothing until it is
refilled.
Refilling is the slower half — the President may appoint into a vacancy at once, while an
elected seat waits for the court's next scheduled election. Removal for cause remains
impossible; absence is not cause, and treating it as such would be the loophole this rule
exists to refuse.

The court is not decorative. Two thirds of it constitutes the *register authority*, which
governs the citizen register itself, administers the validator pool, and can strip an elected
or earned office. It is also the fraud origin for education credentials and, together with
the council, the slashing origin for staking scores.

**The council** is the parliament's own standing body: a collective of up to a hundred whose
roster is written from the sitting Meclis rather than elected separately, so it holds no
mandate of its own and cannot outlive the house that seats it. As in the house and the court, a
seat that does not vote on a motion is counted as not agreeing. It matters in three places and
nowhere else — it is an alternative arm where the court or the president would otherwise act
alone, it is half of the slashing origin for staking scores, and a single member of it may
freeze a suspicious staking-score submission pending review. That last one is deliberately
cheap to use and cannot take anything: freezing is not slashing, and only the two bodies
together can slash.

### 5.5 Serokwezîran — the Prime Minister, and the cabinet

The President nominates; the Parliament confirms. Neither alone suffices, and either may end
it. Once confirmed, the Prime Minister appoints and dismisses the cabinet alone — seven named
ministries (finance, defence, justice, education, health, infrastructure, culture) plus
general ministers without portfolio.

Two ministries carry spending authority, and they are the subject of Section 9.

### 5.6 The civil service

Twenty-four professional offices, from judge and prosecutor to notary, registrar, tax
collector, ambassador and teacher. Any minister or the President may nominate; nobody may
nominate themselves; every nomination needs a trust score of at least 75 and lapses in seven
days.

A nominee is a citizen. A nominator may have ten names open at once, and a name that is
refused for either reason pays the ordinary fee for the attempt: the exemption is for the
office's work, not for trying. Whoever put a name forward may withdraw it and the President
may turn it down; one he has not answered in seven days anybody may clear from the record. A
name that has gone to the Parliament is not a stranger's to clear, because the house's vote
runs as long as the deadline does.

**None of the twenty-four can be seated by the President alone.** Twenty-two of them add to
their holder's trust score — every one but the treasurer and the ambassador, which are offices
and count for nothing — and standing divides every reward, while a notary's attestation is
what the register relies on. One person filling an ally's share is what the rule exists to
stop, so for those twenty-two it is fixed: the President says yes, either to a minister's name
or by nominating himself, and the Parliament confirms. The Parliament cannot waive it, office
by office or otherwise. The treasurer and the ambassador need the Parliament's confirmation at
founding, and for them the list is amendable **only by the Parliament**; the executive cannot
shorten the list of offices it does not control.

The register's own grant follows the same line. A professional tiki the President grants
there is only a nomination until the Parliament confirms it; a council majority, which names
nobody, cannot grant one at all. Only Root grants it directly — sudo while sudo lasts, then the
referendum track, where every citizen counts once.

**Removal follows the office, the way it does in a working state.** Four kinds:

- **Of the President's confidence** — the ambassador, the spokesperson, and the prosecutor, on
  the American model where prosecution is an executive power. The President removes them alone.
- **Held during good behaviour** — the judge, the jurist, the notary whose attestation the
  register relies on, the mediator, and the treasurer who creates money. No executive hand
  reaches them: only the Dîwan removes them, and the treasurer's seat cannot be emptied by
  appointing a successor, which would be a removal by another name.
- **Oversight** — the inspector and the quality controller. The President may propose a
  removal, with a reason; the Parliament decides.
- **The career service** — every other post, from tax collector to teacher. The President
  proposes a removal with a reason anyone can read, and the Dîwan reviews it before it takes
  effect. In most states the agency dismisses and the official appeals afterwards; reviewing
  first comes to the same thing without anyone wrongly out of office while an appeal waits.

A proposal lapses if its author leaves the presidency, and dies with the holding it was aimed
at, so it cannot be kept for a later appointment. Root still removes any of them.

**An appointee leaves when a successor is appointed, and leaves retired.** A single-holder
office — the Prime Minister, a named ministry, the ambassador — moves to the new
appointee, and the holder it is taken from is given **Xanenişîn**, the record of retirement. It
grants nothing: no vote, no origin and no qualification reads it, and no admin can grant or
strike it. It is not given on dismissal, which is not a retirement, nor when an election ends a
seat, which is a term ending. It carries no trust standing until governance decides it should,
because standing divides every reward and a figure there would be a pension.

### 5.7 The `.kurd` names — an address no foreign court can rewrite

A state's sites are what an attacker most wants to replace, and an ordinary domain answers to
whoever runs its registry. The People chain keeps its own register, **Navnisan**. A `.kurd`
name resolves to an account and to content: a site on IPFS. A wallet reads the name straight
from chain storage, so opening `dks.kurd` does not depend on a DNS server that a court can
order to lie. Every origin that can change the register is on the People chain; nothing in it
is writable from another chain.

**There are two kinds of name.**

- **Leased** names are open to anyone. A lease runs for one to five years at a time, and a
  renewal can reach at most ten years ahead. Yearly rent depends on length: 500 HEZ for three
  letters, 100 for four, and 10 for five or more. The Parliament can change these prices. The
  rent goes to the treasury and is never burnt. A buyer first commits to a name without
  revealing it, then reveals it between one minute and one day later, so nobody watching the
  chain can buy it out from under them. A lapsed lease has thirty days' grace, in which only
  its last owner may renew it.
- **Granted** names are given by the Parliament, free, and never expire. They cannot be sold
  or transferred, and neither can any name beneath them. Six zone roots (`gov`, `edu`, `mil`,
  `int`, `org`, `net`) and eighteen names under `gov.kurd` exist from genesis. Fifty-nine
  top-level labels can be bought by nobody: the offices, so that nobody passes for the
  President with `serok.kurd`; the nation and its four parts; ten cities, for their
  municipalities; the state's own services; the names a phishing page would want; and the
  founder's two. Only the Parliament can grant them.

Every name may carry subnames, up to four levels deep. A subname dies with its parent.

**An institution's name changes slowly.** Its own manager may propose a new account, content
or owner, but the change waits one day before it takes effect, and the Parliament can cancel it
in between. A news feed's daily anchor is the one exception: it can only move the same feed
forward.

**The court stops an abused name.** The Dîwan, by two thirds, suspends a bought name for up to
thirty days at a time. To take it back for good, the court schedules a revocation, which waits
seven days. A revoked label is then locked, so the same hands cannot buy it again; the
Parliament may unlock it. Because the court can take days to sit, an emergency council of five
people appointed by the President can suspend a name at once when three of them agree. Such a
suspension ends by itself after three days and can be used only once on each registration. The
court may lift it or replace it with its own at any time: the council buys time, the court
decides. A suspended name resolves to nothing. Institutional names are outside all of this;
they answer to the Parliament.

---

## 6. Trust

Trust is a single number between zero and a thousand, recomputed per citizen, and it is the
currency of standing in this system — for candidacy, for endorsement, for the validator pool,
and for the citizens' share of the reward pool.

It is composed of four measured parts, each normalised against its own maximum and weighted:

| Part | Weight | Measures | Maximum |
|---|---|---|---|
| **Perwerde** (education) | 30 | Points from completed, certified courses | 50,000 |
| **Referral** | 25 | Citizens vouched for, net of revocations and of those who left | The score at the current vouching ceiling |
| **Tiki** | 25 | Community and contribution badges held | 1,000 |
| **Staking** | 20 | Size and duration of stake | 100 |

The weights sum to one hundred, and the runtime asserts it. Each part is divided by what is
*attainable*, not by a number written beside it: the education maximum is every rewarded
course taken at full value, and the referral maximum is the score ceiling the register's rules
currently set. A weight that says twenty-five is
therefore twenty-five, and stays twenty-five if a ninety-day referendum moves the ceiling —
a component cannot quietly stop being able to reach its own top.

Two properties follow from the arithmetic, and both are intentional.

**Zero stake is zero trust.** The staking part is not merely weighted; it is a gate. A
citizen with no economic exposure scores zero however educated or well-connected. Standing
requires something at risk.

**But capital is the smallest component, and it is not the only thing that can be given.**
Stake carries the lowest weight of the four, and its own scale saturates: the amount tiers stop rewarding size above 750 HEZ, and the largest
remaining multiplier comes from *holding for twelve months*, not from holding more. Beyond a
modest threshold, patience buys more standing than wealth does.

**A stake that grows is younger in the measure it grew.** The time behind a stake is kept in
the proportion the old stake bears to the new one: adding a hundredth costs a hundredth of the
time, doubling the stake halves it, and a stake made a hundred times larger keeps a hundredth.
Growing in steps arrives where growing at once does, so nothing is gained by splitting an
increase, and a reward compounded into the stake costs next to nothing. Twelve months cannot be
earned on a little and then spent on a lot.

**Offices are excluded.** Holding an office adds nothing to the tiki component — the code
filters offices out before summing. Otherwise power would compound: an office would raise
trust, trust would qualify for more offices, and the register would drift toward whoever
already held it.

**Where the stake figure comes from.** This chain reads a citizen's stake in one of two ways.
The first, for stake on the Asset Hub, needs nobody's word: anyone may submit a proof that
reaches the account's bond under a relay block this chain has kept, and the proof either hashes
to that block or is refused. It is free when it changes what is recorded, so a fall in somebody
else's stake is as cheap to report as a rise in one's own, and it overrides any figure a notary
has filed. A proof that carries more than the reading of it needs, by over two kibibytes, is still taken and pays its fee: the refund is for the proof, not for whatever is sent with it. An account that proves its own stake locks 1 HEZ behind it, and the stake then counts
as still there without anyone confirming it again. Whoever proves that the stake has since fallen by
more than one percent is paid that HEZ, so a stake withdrawn the day after its proof is worth
someone's while to report. An account that tells its own fall keeps the deposit, and has it back
when it proves the stake gone. A stake with no deposit behind it, or a figure that was not proven, is confirmed
only as of when it was written. The second, which also covers direct staking on the relay chain, is a notary's
report. A notary must first lock 50,000 HEZ as a bond, and a report waits an hour before it
counts. In that hour any member of the council can freeze it, and the court or the council can
then hand the bond to the treasury. For anything not standing on such a deposit, the twelve-month
clock counts only up to fourteen days past the newest confirmation. If confirmations stop, the multiplier stops with
them, rather than climbing on data nobody is checking any more.


### 6.1 Perwerde — learning the state counts, and truth it does not own

**The state does not manufacture ideology.** Beliefs, philosophies and political positions
belong to citizens, to their communities and to civil society. The state's part is to referee
among them and to provide the services everyone needs, not to take a side in what people think.
Education is where a state is most tempted to forget this, because a single curriculum is the
cheapest way to make every citizen alike, and a population that has memorised the same answers
is easy to govern and incapable of finding new ones. Perwerde is built on the opposite
principle: what is taught is a body of understanding that stays open to doubt, test and
revision — what is true today is not promised to be true tomorrow — and the institution's task
is to make learning possible and to record it honestly, not to certify that what was learned is
the truth.

**The mechanism follows from that.**

- **Anyone may learn.** Any account may enrol in any course, citizen or not, and what a
  non-citizen learns counts once they are a citizen. In a full class a citizen may take the seat
  of a non-citizen who has no result yet, and nothing else ranks one learner above another.
- **The chain holds no syllabus.** A course is a name, a description and a link to content kept
  off chain. There is no call that edits, filters or approves what a course teaches.
- **Teachers are graded by teachers, never by an office.** The teacher records pass or fail; no
  result counts until five other teachers (Mamoste) ratify it, and a teacher can neither enrol in
  nor ratify their own course. Neither the minister nor any other officeholder grades anybody.
- **A course's worth is fixed when it opens**, at most 1,000 points, so no teacher can give one
  student more than another for the same work. It runs at least three months and at most a
  year, and results nobody will ratify expire and award nothing.
- **Teaching is earned.** The Mamoste title comes from completed courses — 15,000 points over at
  least five. To start the first examining boards the education minister may name at most a
  hundred honorary teachers, and no more.
- **Fraud goes to the court.** The minister can report a course; only the court can annul it, and
  annulment takes back every point the course awarded and stays on its ratifiers' record.
- **Learning is not rationed; its political weight is.** Fifty completed courses count toward
  standing. Study beyond that is free and is still recorded, but it adds no weight.

**What the state does decide, and why it is narrow.** Education is thirty of the hundred points
of trust, and trust is candidacy for office, so somebody must decide which courses count toward
standing — otherwise standing could simply be printed. That decision belongs to two elected
authorities, each of which can act without the other: the council at a majority, and the
President (and, during the founding period, root). Neither can keep a course out of the register
by refusing it — the President is the counterweight to a council majority closing ranks, and the
council to a President acting alone. It is a decision over what the register
*counts*, never over what may be taught, learned or published: a course the state declines to
count can be taught and followed anywhere; it carries no standing, and nothing more.

The state does not decide what its citizens think. It provides, and protects, the conditions in
which they can think for themselves.

---

## 7. TNPoS — the validator pool

Nominated proof-of-stake elects the wealthiest set that nomination can assemble. Over time
that is the same set. **TNPoS breaks the correlation by construction**: it fills the committee
from nine independent strata, and gives each stratum the same number of seats regardless of
how much stake sits behind it.

### 7.1 The nine strata

| Stratum | Admits a citizen who has | Answers to |
|---|---|---|
| **Stake** | Any staking score above zero | The market |
| **Meclis** | A seat in the elected house | The house |
| **Dîwan** | A seat on the court | The court |
| **Perwerde** | Any education score above zero | Accredited institutions |
| **Tiki** | Any community score above zero | The community |
| **Welatî lottery** | Trust above forty — more than the cheapest act | Nobody; the pool dilutes |
| **Geography** | An attested belonging to a part of the nation | A notary, undone by the court |
| **Tenure** | A year of unbroken, offence-free membership | Nobody; only elapsed time |
| **Infrastructure** | Forty-eight sessions validated, and no pattern of failing with others | Nobody; the chain's own record |

The third column is the one the security argument counts. Two strata answering to the same
institution are one stratum, and eight distinct answers is what "nine independent gates" has to
mean before it can be claimed.

Each stratum seats **three** validators. A full committee is **twenty-seven**.

The stratum named Dîwan is the court of §5.4, and a seat there confers no judicial
office in the other direction: a judge who validates is a judge who runs a node, and the court
still decides as a body of two thirds. Its floor is the one exception in §7.3, and the court's
size is exactly the reason for it.

The security argument rests on the strata being gated by *different* authorities: two strata
answering to the same institution are one stratum, not two, and the committee's independence
is counted from that number. All nine gates are measured on this chain today, and
they are nine different measurements. Stake, education and community tikis each read their own
score. The parliamentary and judicial strata read the membership they are named after, so a
citizen with a perfect trust score and no seat is refused by both. Geography reads an attested belonging — where a citizen is
*from*, not where they are sitting. Somebody from Rojava living in Germany marks Rojava: this is
the register of a dispersed nation, and what is worth spreading seats across is which part of it
a person comes from. Six are recognised: **Başûr, Bakur, Rojava, Rojhilat, the diaspora and the
Caucasus**, the last two for citizens whose belonging is to neither of the four. A citizen may
ask for a mark once twenty-five settled referrals stand behind them, a notary confirms the
region they claimed and no other, the court can cancel it — and the citizen can take it back,
because it is volunteered and nothing else asks for it. Where a validator's machine physically
stands is a different question, and the ninth stratum answers it by measurement rather than by
asking. The three seats rotate across the regions
rather than pooling — six complete a cycle in two eras — because three seats drawn from one pool
would go to whichever region is most populous and the label would decide nothing. Tenure
reads unbroken, offence-free time in the pool and answers to no authority at all: it is the one
qualification that cannot be granted, bought or manufactured. Moving between strata does not
break it — a member never stops being in the pool — but leaving does, and so does an offence, so
a validator who equivocates begins that record again rather than waiting out a ban. The open lottery asks only that a
citizen has done more than the cheapest possible act — its bar is exactly what an account that
stakes the smallest tier and does nothing else scores — because that stratum's security is the
size of the pool rather than the height of its bar, and a hard gate there would duplicate one of
the other eight and shut out the ordinary citizens it exists to seat.

Infrastructure is the ninth, and it is the only gate that asks for *work done*. Forty-eight
sessions seated, no ban, and no repeated pattern of failing alongside others. The other eight
are passed with money, an identity, a vouch, a seat or a signature; this one is passed by having
validated, which nobody can grant and no manufactured account arrives holding.

**It measures failing together rather than being apart, and that is deliberate.** Location
matters only because validators in one place go down at the same moment, and that moment is the
only consequence of shared infrastructure that reaches a chain at all. So the relay reports, at
the end of each session, who was seated and who authored nothing; one name is an operator's own
outage, eight names is eight operators who share something. A session where more than half the
committee is down marks nobody — that is the network having a bad day, and counting it would
mark every honest operator at once.

**It disqualifies; it does not certify.** A cluster that has never had an outage looks exactly
like independent operators, and no measurement from inside a chain can separate them — two
validators that have never diverged leave no trace of their difference. A declaration would not
solve that, only hide it, and would put an authority and a lie where there is currently
neither. What this gate does is make shared ground detectable once it costs anything, and it
says so rather than promising more. The
figure to hold onto is therefore this: **nine strata are specified, and the count of
independent gates is what the network should be judged on at any given moment.** It is
published on chain, and it is not nine yet.

### 7.2 Membership is a gate, not a ranking

This is the part that most distinguishes TNPoS from anything score-weighted. Inside a
stratum, a higher trust score buys **no advantage whatsoever**. Nor is admission permanent:
every gate is read again at each draw, so a member whose term ended, whose court seat was
vacated for silence, or whose mark the court cancelled stops being drawn in that era rather
than at whatever point they get round to leaving. A gate read only at the door disqualifies
nobody already inside. The score decides whether you
are in the pool; a uniform random draw decides whether you sit. The wealthiest citizen and
the barely-qualified citizen have the same chance in the same stratum.

Two things stand in front of every gate. A candidacy needs a validator's bond on the Asset Hub
— ten thousand HEZ, reported to the People chain each era and read again at every draw, so a
member whose bond lapses stops being drawn — and relay session keys, which only a bonded
candidate may register and which may change at most once an era. The Asset Hub caps its
validator set at the size of one bond report, so every bonded account is named in it.

The pool is bounded, because seating reads the whole of it in one block, and **each stratum
holds an equal share of that bound**. Without the share, the strata cheapest to enter could
fill the pool and leave the house and the court, two hundred and one and eleven people, with no
room — and since their seats are never handed to anyone else, filling the pool would switch
them off. A member who no longer stands keeps no claim on a place: anyone may remove them, at
no charge, on an answer the chain holds itself — a stratum no longer drawn from, missing keys,
or a gate that says no. Nobody can be removed because a notary's report is late, because a
report from another chain left them out, or while they are still serving out the tenure period.

The draw is seeded by commit–reveal — commitments in the first third of the era, reveals until
its half — mixed with the relay chain's BABE randomness for the epoch the draw falls in. The
reveals alone would not do: a member who is the only one to commit could try preimages against
the public pool until the committee suited them. The relay value is public from the start of
the epoch before, up to two hours ahead, so everything a committer or a member controls is fixed
three hours before the draw: when the commit third closes, each stratum's candidate list is
frozen and the draw reads the frozen lists (less anyone banned since), and from then until the
era turns nobody may join the pool, leave it, switch stratum or withdraw keys. Dropping one's own
eligibility after the freeze moves nobody up a list. There is no draw without the relay value;
it is one value for the whole epoch, so the collator building a block cannot choose among values
by choosing a relay parent or by leaving it out of its proof. An era nobody committed to is drawn
from the relay value alone, so the committee rotates whether or not anyone commits. What remains
is BABE's own: relay authors at the end of the epoch that fixes the value can withhold their
blocks. Ring-VRF removes that in phase 2.

### 7.3 The floors that refuse to seat a weak committee

A stratum with fewer than **fifty** eligible members is not seated at all, and **its seats are
not redistributed**. The court is the single exception and carries its own floor of three, which
is its seat count: fifty is sized against an adversary who can *manufacture* eligible members,
and a seat on an eleven-member court cannot be manufactured — taking six of them means taking
the house and the presidency together, at which point three validator seats are not what stopped
anybody. Applying fifty there would have left the judicial stratum permanently unseatable, since
eleven can never be fifty. A committee is refused if it draws from fewer than five strata, or has
fewer than fifteen members, or more than sixty-four.

Refusing to fill a committee is a safer failure than filling it from whoever happens to be
available, and the code treats it that way: a thin field produces a smaller committee, never
a captured one.

### 7.4 What the committee needs to act

| Committee | Quorum | Halt | Fork |
|---|---|---|---|
| 27 (full) | 19 | 9 | 11 |

Quorum is two thirds plus one. The halt threshold is the number who can stop the chain by
abstaining; the fork threshold is the number who would have to collude to split it. Both are
derived from the committee size rather than fixed, so a smaller committee is honest about
being easier to disrupt.

### 7.5 Misconduct costs standing, and separately costs money

TNPoS itself touches no funds. Its sanction is exclusion: unavailability bans a validator for
twenty-four eras, equivocation for three hundred and sixty. Withholding a committed seed reveal
counts as unavailability, so the last revealer cannot steer the draw for free. A draw forced before the reveal window has closed ends a round nobody could finish, and those who had committed to it are not counted as withholding. A ban may only ever be extended,
never shortened, and removal from the committee is immediate.

Economic slashing is the Asset Hub's business, and **nothing is burned**. Slashed HEZ is
resolved to the treasury. Burning an inflating token would hand the confiscated value to
everyone still holding it — a quiet dividend paid by the victim to the bystanders. A penalty
should become something the state can spend. A validator that has no exposure is charged on what it has bonded, unbonding
included, and its slash is applied as soon as the offence is processed rather than deferred;
what it has unbonding stays locked while it validates and for one era after, and while an
offence charged on it waits to be processed, so an offence
still travelling from the relay finds the stake where it was.

---

## 8. Two tokens

HEZ and PEZ are not two flavours of the same thing. They answer to different authorities,
live on different chains, and behave in opposite directions.

### 8.1 HEZ — the currency

The native token of the relay, the Asset Hub and People. One HEZ is 10¹² TYR. It pays fees,
it secures the network, and it inflates.

**Two hundred million HEZ exist at genesis**, and the split is:

| Allocation | Amount | Held on | By |
|---|---|---|---|
| Presale | 100,000,000 (50%) | Asset Hub | A keyless pot |
| Treasury | 40,000,000 (20%) | Asset Hub | A keyless pot, less 1,000 → the validators' stashes |
| Airdrop | 40,000,000 (20%) | Asset Hub | A keyless pot |
| Founder | 20,000,000 (10%) | Relay | The founding account, liquid, less 1,200 → root's three signers, 3,000 → the founding office, 297,000 → the genesis validators' stakes, and existential-deposit seeds for the system accounts |

Two of the four are minted lighter than their share, and every carve-out is a subtraction
rather than an addition, so the four still sum to exactly 200,000,000. The validators' initial
stashes come out of the treasury's share and are minted on the relay, because that is where the
accounts that need them are.

Several carve-outs come out of the founder's. Two exist so that a first action can pay its own
transaction fee. Root's is one: twelve hundred, four hundred to each of its three signers,
because root is a multisig and a multisig pays nothing itself — the signer who submits pays.
The other is the founding office's, and it is three thousand because the office has to act on
three chains: the People chain, where it writes the register; the Asset Hub, where the pots it
spends from are held; and the relay. The third is the genesis validators' stake: 11,000 for
each of the 27 genesis validators, 297,000 in all, minted on the Asset Hub where it is bonded —
10,000 each bonded at the validator floor and 1,000 beside it for fees. The last are
existential-deposit seeds for the accumulation accounts and the collators' pots, a fraction of
one HEZ, without which every fee smaller than the deposit would be silently burned.

That office is the holder of `Tiki::Serok`, and the state cannot be founded without it. The
register is closed to messages from other chains, whatever origin carries them, so the relay's
root cannot seat the first parliament however loudly it asks. The People chain has no root key
of its own, and its root track wants a referendum, which wants an electorate that does not exist
on the first day. So the first officeholder is named in the People chain's genesis and signs
from there. Neither budget is a treasury: measured, five root calls on a running chain cost
0.000641 HEZ in total, so a thousand is a fee budget with a very wide margin and nothing more.

Three of the four are keyless: no seed produces the account, so the balance leaves only
through an authorised spend. The fourth is the founder's, and it is property rather than a
fund — held on a key, and liquid from the first block. That is deliberate, and it is stated
here rather than left to be discovered.

It is liquid because it is the network's launch capital. A chain secured by stake cannot seat
the validators that produce its blocks until somebody has staked; at genesis there is no
market and no one else holding HEZ, so the founder's share is what the first validators are
bonded with and what the founding team is paid from. The undertaking is that it is **lent to
the network's security rather than sold** — put behind validators so the chain has weight
defending it, and returned to circulation as the roll and the market can carry it.

That is an undertaking and not a lock, and the difference is the point of this document: no
runtime rule enforces it. What makes it checkable is that the account is public and the
ledger is public: every transfer out of the founding account is on the chain, with its
destination, its amount and its block. Whether the HEZ went to a validator's stash or
somewhere else is not a matter of trust — it is a query anyone can run, against an address
published here. An undertaking that can be audited is a different thing from one that has to
be believed.

**Circulating supply** is counted as the HEZ that has left the keyless pots — presale releases
once paid, airdrop payments, treasury spends — plus emission paid out since genesis. HEZ still
in a pot, or in a presale release whose lock has not ended, is not circulating. At genesis that
figure is zero. The founder's share is liquid and so is not hidden in that count either: it is
reported on its own line, against the founding account's published address, so anyone who
counts liquid HEZ the way an exchange aggregator does can add it, and anyone can check how much
of it has moved.

What the runtime does enforce is on the other side of the ledger — the founder's PEZ.

The founder's **PEZ** is the share that waits, and there the rule is in code. It is minted
into a keyless pot and leaves only when the population gate fires — the same latch, in the
same call, that starts the citizens' payments. If the roll never reaches the threshold the
founder's share stays locked as permanently as the citizens' does. The two allocations are
treated differently because they do different jobs: the HEZ brings the network up, and the
PEZ is a share of what it becomes.

The treasury's share is minted into the treasury pallet's own account on the Asset Hub, which
is where the pallet that spends it lives. The relay has no treasury pallet, so money held
there would have had authority nowhere: a pot with no governance path, reachable only by a
key. Splitting the money from the authority that spends it is exactly the failure this
architecture exists to prevent, and it is not excused by the two halves belonging to the same
state.

The relay mints the founder's twenty million, the validators' initial stashes, and a hundred
and eighty million of **escrow** — the mirror of what the Asset Hub holds, so that a teleport
moves a token rather than creating one. The Asset Hub mints the three pots and, mirroring the
relay, 19,703,000 of escrow behind the relay's own share and the founding office's budget on
People. The escrow is
not supply: it is the same HEZ, held on one side and represented on the other, and each
chain's turnout figure excludes its own so that governance is not distorted by its size.
Adding the two chains' issuance figures together is therefore wrong by construction — half of
each is the other's holdings seen from across a teleport. The runtime carries a test that builds the genesis and adds up
what is actually in it, asserting owned plus escrow equals exactly two hundred million —
constants are not what a chain mints, so the test reads the genesis rather than the
constants.

**Inflation is bounded and its base is fixed.** The rate is a governance parameter, eight
percent by default, hard-capped at ten percent by a constant no parameter can exceed. It is
applied to a *fixed base of two hundred million*, not to total issuance — so the emission
does not compound, and at the default it is sixteen million HEZ a year, of which fifteen
percent goes to the treasury and the rest to those securing the chain. Only the Treasurer, an
office on the People chain, may change the rate — never HEZ holders, and never by more than
one percentage point at a time, no more often than every ninety days.

**How the stakers' share is paid.** The eighty-five percent is one pot per era, shared among
the committee the People chain seated. Each member's part is proportional to its trust times
the work the relay recorded for it that era, trust measured against the committee's highest.
Inside a member's part the split is fixed by the protocol, not by the member: half to the
validator, half to the nominators backing it in proportion to their bond, whatever commission
the validator declared. What the protocol owes no one goes to the treasury rather than going
unminted: the nominators' half of a validator that has none, the share of work done by anyone
the committee did not seat, and all of an era in which no work was recorded. A reward that is
owed but never claimed within the chain's history depth is not minted. A validator cannot
start validating on the Asset Hub with less than ten thousand HEZ bonded, and a member without
a stake there has no exposure, so its part goes to the treasury too. The Asset Hub plans an era
when the People chain seats a committee, so a seated member is exposed — paid, and slashable —
from its first era rather than from whenever the Asset Hub's own clock came round; the clock
resumes only if no committee arrives for a full era.

**What a fixed base means for a holder.** Because the rate applies to the fixed two hundred
million rather than to circulating supply, emission does not compound: the same number of HEZ
arrives every year, and the *effective* rate falls as the supply grows — about eight percent
in year one, four and a half in year ten, under three by year twenty-five. Supply is
nonetheless unbounded. It doubles in roughly twelve and a half years and triples in
twenty-five. A genesis holder who never stakes is therefore diluted linearly and permanently,
and this is a property of the design rather than an oversight: the emission buys validator
security, which a state cannot pay for out of fees it does not yet collect. Stated plainly so
that nobody has to derive it from the schedule.

Emission is not the only income. Transaction fees on the relay split **eighty percent to the
treasury and twenty percent to the block's author**; on the teyrchains the whole fee goes to
the collator pot, which is a collator's only income, since inflation pays the relay's
validators and not them.

### 8.2 PEZ — the franchise

An asset on the Asset Hub, asset id one, **five billion units, fixed forever**. No inflation,
no mint path, no burn path.

Its owner, issuer, admin and freezer are all one keyless account derived from a pallet
identifier. **No seed produces it, so nobody holds it.** PEZ cannot be minted, force-frozen,
or destroyed, because there is no account that could sign it. Beyond that, a call filter
refuses `mint`, `burn`, `force_create`, `force_asset_status` and `start_destroy` for asset one
arriving over a cross-chain message — so even the relay's superuser cannot reach it.

| Allocation | Amount | Held by |
|---|---|---|
| Treasury + rewards pool | 4,812,500,000 (96.25%) | Keyless treasury pot |
| Founder | 93,750,000 (1.875%) | A keyless pot until distribution activates, then the founding account |
| Presale | 93,750,000 (1.875%) | Presale custody |

The founder's PEZ is locked — unlike the founder's HEZ, which is liquid (§8.1) — and released
at the same gate as the citizens' distribution, described in §8.3: none of it moves before the state has the citizens it exists to
pay. The symmetry is complete rather than convenient — if the roll never reaches the
threshold, the founder's share stays locked as permanently as the citizens' does. That is the
point of binding the two to one latch instead of two schedules: the people who built this
cannot be paid by a state that never came into being. The presale's share is held by a custody account rather than a pallet because it is sold
and therefore has to move; it answers to a board rather than to a single key.

### 8.3 The halving

The rewards pool is not distributed by decision. It is released by arithmetic, monthly, and
the amount halves every forty-eight releases — approximately four years.

The first period releases half the pool across forty-eight months: about **50,130,208 PEZ**
per month. Release forty-eight pays half that, release ninety-six half again, and the amount
reaches zero when halving has consumed the last unit of the smallest denomination — around
the sixty-sixth halving, which is roughly two hundred and sixty years out. Each release is
derived from the release index rather than accumulated, so no drift is possible and no missed
release can be double-paid.

Every release splits the same way: **seventy-five percent to the incentive pot** (the
citizens' share, distributed by trust) and **twenty-five percent to the government pot** (the
state's budget). Nobody signs a release. Once the schedule is running it happens on block
initialisation, and no office can bring one forward or hold one back.

**But the schedule does not start at genesis. It starts at a hundred thousand citizens.**

Nothing is released — not the citizens' share, not the state's budget — until the register
reports that the roll has passed a hundred thousand. The report is automatic, it is made by
the chain that holds the register rather than by anyone who could be asked to make it, and it
latches: once crossed, a later fall in population does not stop the payroll, because a state
that stopped paying its citizens the month its population dipped would be worse than one that
never started.

The reason is arithmetic. The first month pays about fifty million PEZ. Divided among two
hundred citizens that is a founding distribution wearing a payroll's clothes; divided among a
hundred thousand it is what it says it is. The threshold is the point at which a single
month's share stops being large enough to be worth forging the register for — which is the
same security argument §4 makes, applied to the money instead of the roll.

Two consequences follow, and both are written into the chain rather than promised here. The
**founder's allocation is bound to the same gate**, so the first tokens that move for the
people who built this are not earlier than the first tokens that move for the people it was
built for. And if the threshold turns out to be wrong, a **ninety-day referendum of the
citizens already admitted may lower it once** — the same track that governs the register's own
rules, on the same reasoning: a number that could lock the pool forever should be answerable
to the people the pool belongs to, and to no office at all.

---

## 9. The five funds, and who may move them

This is the section the architecture exists for. Every fund is on the Asset Hub, and every
authority over the state's money is on the People chain. The single exception is the HEZ
treasury: it answers to a spender track rather than to one named chain, because the authority
over it is the economic franchise itself and therefore sits with the holders. Read each row as a sentence: *this office
proposes, this body decides, this fund pays.*

### 9.1 The map

| Fund | Token | Who may propose | Who decides | How it pays |
|---|---|---|---|---|
| **Treasury** | HEZ | Network governance, by spender track, at five tiers from 250 to 1,000,000 HEZ | The referendum on that track | Payout within 30 days |
| **Airdrop pot** | HEZ | **The Prime Minister** | **The President** — and the **Treasurer** as a second signature above 1,000,000 HEZ, with a seven-day delay | Payout within 30 days |
| **Presale pot** | HEZ | **The Finance Minister** | **The Parliament**, by simple majority | Payout within 365 days, after the lock |
| **Government pot** | PEZ | **The Finance Minister**, bounded by the approved budget | The Parliament, when it passed the budget | Immediate transfer |
| **Incentive pot** | PEZ | No proposal — a citizen claims | The trust score, arithmetically | Immediate transfer |

**The presale has no lock of its own; each release carries one.** A release is either paid as
soon as Parliament agrees, or locked for a whole number of months, from one to a hundred and
twenty, where a month is thirty days counted from the block the Finance Minister proposed it.
The term is written into the proposal Parliament votes on, beside the beneficiary, the amount
and the terms of the sale, so the lock is decided per sale and is public before the vote. During
the lock the HEZ stays in the pot: the People chain does not send the payment until the term
is over, so the buyer holds nothing that could be sold early. Once sent, the payment is
claimable for 365 days; an unclaimed one is voided and the HEZ stays in the pot.

### 9.2 What the funds refuse

**A ceiling on one payment is not a ceiling on spending.** The airdrop pot pays on two
signatures below a million HEZ and needs the Treasurer above it, which bounded any single
payment and nothing else: a million could be moved, and then another million, until a
forty-million pot was empty and the office being skipped was the only one that would have
noticed. The pot now remembers. Recent payments drain away over a month rather than resetting
on a boundary — a window that resets is worth twice its ceiling to whoever reads the clock —
and once three million have moved inside one, the Treasurer signs and the week's wait applies
however small the next payment is.


Four of the five funds name **exactly one chain** they will accept instruction from: the
People chain. Not the relay. Not root. Not a key. The airdrop pot, the presale pot and both
PEZ pots are configured with an origin that matches the People chain's location and has no
root arm at all — the arm was never built, which is a stronger statement than one that was
built and then disabled.

The consequence, with §2.1's caveat carried forward: **the relay's superuser cannot spend the
airdrop, the presale, or either PEZ pot without replacing the runtime that refuses it.** It
can halt the chain and it can reject a proposed spend, but there is no call it can make that
pays it. To move that money by an ordinary act it would have to become the People chain, and
the People chain is a register of elected offices.

The HEZ treasury is the exception, and it is the exception on purpose. Its five spender tracks
are conviction voting over HEZ — the economic franchise deciding an economic question — and
root is an additional arm above them. It is the fund of last resort, and the one place where
the network's own governance rather than the state's holds the purse. It is also the only
fund whose ceiling is a track rather than a chain, which is why it is the one a reader should
watch.

### 9.3 A payment, end to end

The airdrop path shows the whole shape:

1. The **Prime Minister** proposes an amount and a beneficiary.
2. The **President** approves. If the amount exceeds one million HEZ, the **Treasurer** must
   also sign, and the payment cannot execute for seven days after the last signature — a
   cooling period proportional to the size.
3. **Anyone** may then execute. Execution is permissionless because every discretionary
   decision has already been made and recorded; what remains is arithmetic, and arithmetic
   should not wait on a signature.
4. The People chain sends a message to the Asset Hub naming the pot, the beneficiary and the
   amount. The pot's origin check confirms the sender is the People chain.
5. The beneficiary collects, within the payout window.

Every step is an event. The proposal names its proposer, the approval names its approver, and
the amount is on the wire in the clear.

### 9.4 The budget

The government pot is not spent proposal by proposal. The Parliament passes a budget, which
credits an approved figure; the Finance Minister then spends against that figure and cannot
exceed it. This is the ordinary shape of public finance, and it is enforced by a bound rather
than by an audit after the fact.

### 9.5 The citizens' share

The incentive pot is distributed per epoch, weighted by trust: a citizen's share is their
trust score over the network's total active trust, times the epoch's pool. Ten percent of each
epoch is reserved for holders of role badges. Unclaimed rewards are clawed back after a week
so that the pool cannot silently drain into abandoned accounts. The pot keeps PEZ's minimum
balance on the Asset Hub and pays nothing smaller than it, because a payment the Asset Hub
would refuse must not be recorded as paid.

No office signs a citizen's reward. It is claimed, and the arithmetic is the authority.

---

## 10. Security

**At the implementation layer**, the runtime is Rust compiled to WebAssembly, and upgrades are
forkless — a defect is patched by a runtime upgrade, not by asking the network to migrate.

**And a defect can be patched in hours, on two keys.** The ordinary route to the relay's root
is the twenty-eight-day referendum, which is the right speed for a constitutional amendment and
the wrong one for something being exploited — and the call that fixes an unknown defect cannot
have been approved in advance. So the court, at two thirds, may put a call hash on the relay's
whitelist, and a whitelisted call confirms in ten minutes. Neither key is enough alone: the
court cannot dispatch what it lists, and what it lists is public for the whole of its
confirmation. The court holds it rather than a ministry because this is the one authority that
has to be used while something is going wrong, and the body holding it must not be the body
most likely to be the reason.

**At the consensus layer**, block production and finality are separate mechanisms, so that a
chain that stops finalising still produces blocks and a chain that stops producing does not
finalise garbage. Equivocation and disputes are reported on-chain.

**At the signature layer, an account can be post-quantum.** Besides the elliptic-curve
signatures every chain of this family accepts, the chain accepts *duqat* ("twofold"): an
sr25519 signature and an ML-DSA-87 signature (FIPS 204, its highest security category) over the
same transaction, and it needs both. A quantum computer that breaks elliptic curves still has
to forge the lattice signature; a flaw found in the lattice scheme, which is young, still leaves
the elliptic curve standing. The account id is a hash of both public keys under a domain tag.
A hash alone is not enough: elliptic-curve signatures are checked against the account id read as
a public key, and about half of all hashes read as one — an account a quantum computer could
then spend from with a plain elliptic-curve signature. So the chain refuses a duqat account
whose id reads as an elliptic-curve key, and the key generator retries until it does not, about
twice on average. Each half of the signature is bound to the scheme, so neither is valid on its
own anywhere else. The price is size: a duqat signature
travels with its key, 7,315 bytes against 64, so a block holds about 530 duqat transfers rather
than several thousand. The lattice half is verified inside the runtime, so no node had to
upgrade for it, and that is the other price: on the reference machine a duqat signature takes
about 0.85 milliseconds to verify there, an sr25519 one 0.07. A transaction's weight is settled
after its signature is checked, when it no longer shows which scheme signed it, so every
transaction is weighed as if it were duqat-signed. The elliptic-curve ones overpay by about
three quarters of a millisecond; in exchange no block can run past its time budget on
signatures it did not count. Its arithmetic is Cryspen's libcrux, whose ML-DSA
is partly formally verified, and the code pins it to known answers from Quantus Network's
implementation, which Neodyme and HashCloak audited: on every key and signature compared, the
two agree byte for byte. What is not post-quantum is consensus:
validator session keys, block production's VRF, GRANDPA finality and BEEFY are elliptic-curve,
because no standard post-quantum replacement for them exists yet. They are rotated keys rather
than stores of value, and they move when a replacement exists. The elliptic-curve account types
stay, for bridges and hardware wallets — and so does the way out of them: every runtime is also
built, on every commit, as an emergency runtime that accepts only duqat. It refuses every
Ed25519, Sr25519 and ECDSA signature and every Ethereum-signed transaction on the Asset Hub, and
changes nothing else. Its spec version is one above the normal build of the same commit, so on
the day elliptic curves are shown broken it needs no new code: the running commit is built with
the emergency switch and enacted as a runtime upgrade through the court's whitelist.

**At the economic layer**, slashing removes stake, and the removed stake becomes treasury
rather than vanishing.

**At the civil layer** — the one this design adds — misconduct costs standing. A banned
validator loses the committee seat, the reward weight, and the candidacy threshold that trust
confers. Trust is not unbuyable — a fifth of it is stake, and another quarter is badges that
institutions award — but the two largest paths into it, education and a record of vouching
that survived revocation, are paid for in time by definition. That is the property the
security rests on: not that standing cannot be bought, but that it cannot be bought
*quickly*, and an attacker who has lost it is starting from where everyone else started.

**And structurally**, the separations are real: the money is on a chain that only accepts
instruction from the register; the register is governed by a court that neither the president
nor the parliament can seat alone; the rules for admission to the register can only be changed
by a ninety-day referendum of the people already in it; and the relay's root can be reached
from exactly one place.

### 10.1 What is built, what was decided, and what is left

A design document that lists only what works is an advertisement. This section is the other
half, and it is written to be complete rather than reassuring: anything here is something a
reader could otherwise find in the code and conclude we had hidden.

**One item is open, and it is new: post-quantum accounts from the first block.** The chain
accepts duqat signatures (§10); what remains is everything that has to produce them. The
foundation's wallets — the Android and iOS apps, the browser extension and the JavaScript
library — create only duqat accounts; genesis allocations and the addresses presale buyers give
are duqat addresses; and the emergency runtime that refuses the elliptic-curve account types,
which is written and compiled on every commit (§10), is rehearsed on Zagros before genesis.
Genesis waits for all three.

**Otherwise nothing is outstanding.** The previous edition of this section listed thirteen
items — ten agreed and unbuilt, three undecided. All ten are built. All three are decided, and
the two that turned out to rest on a misreading of the code are gone rather than answered. What
follows is where each went, and the one thing this design deliberately does not do.

**Closed since the last edition, and described where they belong.** Listed here so that a
reader who was given the previous version can see what moved: the emergency upgrade path (§10),
vacancy on silence and judicial reissue (§4, §5.4), the airdrop's memory (§9.2), the dormancy
rule, the candidacy bar as a share of the roll and free voting (§3.1) — and all nine validator
gates, which now read nine different things rather than six of them reading one (§7.1). Each is
a mechanism and not a promise; the sections named are where it is described, and the code is
what settles it.

**What the register publishes, and why that is a decision rather than an oversight.** No
personal data is on chain: an identity is a hash, and the documents behind it never leave the
applicant. What is public is what people *did* — who vouched for whom, who endorsed whom, how
each account voted. That is deliberate and it is the same principle throughout: acts are public,
persons are not. A vouch that nobody could see would be a guarantee nobody could hold the
guarantor to, and the accountability the register runs on is exactly that visibility.

The protection is that an account is a number and not a name, and the register never learns the
name. It is a real protection and a bounded one: somebody who identifies one account can read
outward along its vouches, and deleting the edges later would not help, because a vouch was an
extrinsic and the blocks keep it. A zero-knowledge membership proof would close that, and it
sits on the roadmap rather than in this list — it is a project, not a gap in what was built.

**And one thing that is not a gap.** There is no proof of personhood, and that is a decision
rather than an omission. A fabricated citizen needs a real one to stand for them, every vouch
is traceable to its signer, and a voucher whose referrals are revoked three times, at a fifth
or more of their vouches, loses the right to vouch until the court restores them. That makes a manufactured population expensive and traceable to whoever signed
for it. It does not make one impossible, and nothing here says it does.

---

## 11. Heritage and independence

Polkadot's open-source code was used as the foundation, and on that foundation a new
ecosystem was built. Both halves of that sentence are meant literally, and the second one is
checkable: nothing in the dependency graph is named `polkadot-`, `substrate-` or `cumulus-`.
All six hundred and seventeen crates were renamed when the code was taken, and the tooling
does not cross over — an application written against `@polkadot/api` cannot talk to this
chain, which is why `@pezkuwi/api` exists. Nothing is fetched from Polkadot at build time;
the code was taken once, and what has happened to it since happened here.

What was taken is the framework: the consensus, the cross-chain messaging format, the runtime
machinery. That is the work of Parity Technologies and the wider Polkadot community, released
as free software, and it is the reason a small institute could build a state layer at all
rather than spending a decade on a consensus engine. The debt is recorded in the files rather
than asserted here: four thousand nine hundred and twenty source files carry a copyright line
naming Parity Technologies alongside the Dijital Kurdistan Tech Institute, and the files this
project has not modified carry Parity's alone.

What is ours is the layer above: the citizen register, the offices and their elections, the
courts, the trust computation, the validator pool, the treasuries and the authority chains
that reach them.

Independence is technical as well as legal. PezkuwiChain is not a Polkadot parachain; it is a
sovereign relay chain with its own validators, its own token, and its own governance. It
shares an ancestry with Polkadot in the way two states may share a legal tradition — visibly,
and without either governing the other.

---

## 12. Licence and legal position

The project is free software, multi-licensed in the pattern its heritage requires:

| Layer | Licence |
|---|---|
| Framework libraries | Apache-2.0 |
| Node and runtime | GPL-3.0-or-later with the Classpath exception |
| Documentation examples | MIT-0 |
| Project templates | Unlicense |

The workspace default is GPL-3.0-or-later with the Classpath exception, and the repository
carries the full text of each licence it uses. Copyright is jointly attributed to Parity
Technologies (UK) Ltd. and the Dijital Kurdistan Tech Institute.

PezkuwiChain is a public infrastructure project of the **Dijital Kurdistan Tech Institute**.
Its software is developed by PEZ KIWI Company (KRG Reg. 40633) in cooperation with developers.
Those who want to contribute paid development work can contact PEZ KIWI Company; those who want
to contribute to a nation's open-source code for free can do so directly on GitHub
(github.com/pezkuwichain).
HEZ and PEZ are utility tokens of a functioning network. They are not securities, not shares,
and not claims on the assets or revenue of any entity. Nothing in this document is an offer,
a solicitation, or investment advice.

---

## 13. Appendix A — Glossary

| Term | Meaning |
|---|---|
| **welatî** | Citizen; the holder of a citizen NFT |
| **tiki** | An office, role or badge recorded against a citizen |
| **Serok** | President |
| **Meclis** | Parliament |
| **Serokê Meclisê** | Speaker of the Parliament |
| **Dîwan** | Constitutional Court |
| **Serokwezîran** | Prime Minister |
| **Wezîr** | Minister |
| **Wezîrê Darayiyê** | Minister of Finance |
| **Xezinedar** | Treasurer |
| **Xanenişîn** | Retired: the record given to an appointee whose office passed to a successor |
| **Navnisan** | The `.kurd` name register on the People chain |
| **perwerde** | Education |
| **qeyd** | The register, and the rules governing it |
| **teyrchain** | A system chain secured by the relay |
| **council** | The parliament's standing collective; its roster is written from the sitting Meclis |
| **escrow** | The relay-held mirror of the HEZ the Asset Hub carries; not supply, and excluded from turnout |
| **root** | A seat, not an office: the People chain's referendum, and a relay sudo key for the founding period — absolute over the relay and over code, but never over the register, which only the People chain itself can write |
| **stratum** | One of the nine pools the validator committee is drawn from, each gated by a different authority |
| **dormancy** | Having taken no part for two years; it removes a citizen from the support denominator and from nothing else |
| **geographic mark** | Which part of the nation a citizen belongs to — not where they live: claimed by the citizen, confirmed by a notary, cancellable by the court, and withdrawable by the citizen |
| **tenure** | Unbroken, offence-free membership of the validator pool; the one qualification no authority can grant |
| **Noter** | Notary; the office whose attestation the register relies on |
| **whitelist** | The relay's fast path: a call the court has listed can be enacted in hours instead of twenty-eight days |
| **wHEZ** | HEZ wrapped one-for-one as an asset so that asset-handling pallets can trade it |
| **wUSDT** | The custodial bridge's representation of USDT on the Asset Hub |
| **bizinikiwi** | The framework layer |
| **HEZ** | The native currency; 1 HEZ = 10¹² TYR |
| **TYR** | The smallest unit of HEZ |
| **PEZ** | The fixed-supply asset backing the citizens' reward pool and the state budget |
| **duqat** | "Twofold": an account whose transactions carry an sr25519 and an ML-DSA-87 signature, both required; the post-quantum account |

---

## 14. Appendix B — Figures at a glance

| | |
|---|---|
| HEZ genesis supply | 200,000,000 |
| Held on the Asset Hub / on the relay / on People | ≈180,297,000 / ≈19,702,000 / ≈1,000 — the validators' relay stashes are carved out of the treasury's share and minted on the relay; root's fee budget, the founding office's three budgets, the 27 genesis validators' stakes (297,000, on the Asset Hub) and the existential-deposit seeds come out of the founder's, and what of those is held off the relay is escrowed on it, so the four allocations still sum to exactly 200,000,000 (the genesis test asserts it to the planck; "≈" covers the sub-HEZ seeds) |
| HEZ inflation, default / ceiling | 8% / 10% of a fixed 200M base |
| PEZ supply | 5,000,000,000, fixed |
| PEZ halving period | 48 monthly releases (~4 years) |
| PEZ release split | 75% citizens / 25% state |
| PEZ schedule starts at | 100,000 citizens on the roll |
| Founder allocation | HEZ liquid at genesis, undertaken as launch capital for validator security; PEZ bound to the population gate in code |
| Presidential term | 4 years, maximum 2 consecutive |
| Parliamentary seats / term | 201 / 4 years (first term halved) |
| Constitutional Court | 11 seats — 6 elected, 5 appointed — 17 years |
| Register-rules referendum | 90-day decision period |
| Support denominator | The active roll, or 100,000, whichever is larger |
| Dormancy — leaves the denominator after | 2 years with no participation; one vote returns |
| Ayes needed to reach root | 2,000 |
| Citizens' initiative threshold | 1% of the roll |
| TNPoS committee | 9 strata × 3 seats = 27 |
| TNPoS quorum / halt / fork | 19 / 9 / 11 |
| Minimum eligible per stratum | 50 — except the court's, which is 3, its seat count |
| Independent gates measured today | 9 of 9 |
| Court seat vacated after | 180 days without a signature |
| Tenure — unbroken pool membership | 1 year; admits on trust until the chain is that old |
| Open lottery — trust floor | 40, exactly what the cheapest account scores |
| Infrastructure — sessions seated | 48 (≈8 eras of being drawn) |
| Infrastructure — co-failure | disqualified by 3 sessions in 90 days failing with more than 3 others |
| Geographic regions | 6 — Başûr, Bakur, Rojava, Rojhilat, diaspora, Caucasus |
| Geographic mark — referrals to apply | 25 settled |
| Airdrop — one payment / a month's payments | 1,000,000 HEZ / 3,000,000 HEZ before the Treasurer signs |
| `.kurd` yearly rent — 3 / 4 / 5+ letters | 500 / 100 / 10 HEZ |
| `.kurd` emergency suspension | 3 of 5 appointed by the President; 3 days, then the court |
| Chains specified / running at genesis | 5 / 2 |
| Duqat signature with its key / transfers per block | 7,315 bytes / ≈530 |
