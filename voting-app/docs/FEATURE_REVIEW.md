# Which election features fit an offline church meeting?

FRCA runs on one laptop, with local WiFi, single-use paper codes, HTML-only phones and a paper fallback. The chairman decides when to reveal results. An improvement must preserve that workflow and the ability to vote anonymously.

## In version 1.6

| Project and idea | How FRCA uses it |
| --- | --- |
| [VoteHost](https://github.com/Cableboy1515/VoteHost) · tally hash and exports | After voting closes, the secretary can download a JSON tally with a Rust-computed SHA-256 checksum. It contains aggregate digital, paper and postal counts by round and candidate. The download refuses a stale checksum if figures change after the page loads. Record the checksum separately when accepting the tally. |
| [OpenSlides](https://github.com/OpenSlides/OpenSlides) · follow-along view | Phones can follow turnout and the final result. Use **View results** on the receipt. Hidden counts stay out of the public polling response. Motions and timed speaking lists would need a separate meeting workflow. |
| [VxSuite](https://github.com/votingworks/vxsuite) · ballot review | The Rust engine rejects duplicate and excessive selections. Review identifies unused selections and explicitly warns about an entirely blank ballot. The voter can still choose a permitted partial or blank ballot. |
| [elector](https://github.com/Ingenium-Society/elector) · local WiFi and paper tokens | Keep the existing offline model. The installed server now finishes pending reviews even if no phone or projector is polling. |

**What the checks mean.** The receipt checks whether the code was used. It shows no choice. The tally checksum allows comparison with a previously retained copy. Anyone able to replace both the file and its checksum can make them match. Neither mechanism proves that a particular selection was counted correctly.

## Next priorities

1. **Separate rehearsals and test recovery**, following [Voted](https://github.com/jomilo-sketch/Voted) and VoteHost. Use a separate rehearsal database. Before going live, identify the target election, show counts of existing votes and pending reviews, and create a consistent SQLite snapshot. Test restore into a new directory and compare totals. Protect the copy like the live database. Avoid automatic deletion of any election. The existing upgrade backup serves a different purpose.
2. **Separate responsibilities and log administrative changes**, drawing from [VESA](https://github.com/Stevesomto/VESA-ONLINE-VOTING-WEBSITE-2026-) and VoteHost. Prioritise read-only observers, a chair who controls rounds and a secretary who exports records. Record role, action, election, round and outcome for opening, closing, manual corrections, resets and exports. Exclude votes, codes and secrets. Chain entries in Rust and have another person retain an independent checkpoint. A chain stored entirely on the laptop can be rewritten there.
3. **Sign accepted exports** after assigning a custodian for a signing key and giving the council an independent way to check the public key. Define key recovery and revocation before using signatures. A signed tally authenticates the export, not the capture of each ballot.
4. **Candidate biographies or photos** could be optional on the pre-vote slate with consent, equal space and an agreed order. Keep the marking screen simple. Avoid receipt-based ballot replacement, which conflicts with the finality of a recorded vote here.

## Separate verification project

[Helios](https://github.com/benadida/helios-server), [Belenios](https://github.com/glondu/belenios) and [ElectionGuard](https://github.com/Election-Tech-Initiative/electionguard) are useful references for verifiable elections. A random receipt appearing on a list alone cannot show that a choice was captured correctly. Never publish a voting code or a hash of the chosen names. A small slate has very few possible combinations.

With HTML-only phones the laptop receives the selections. Encrypting them there leaves the laptop in a position to see or change them first. Before adding trackers or trustee decryption, specify what voters can check independently, how paper and postal counts enter the result, how trustees recover from a missing key, and what happens when a check fails. Prototype separately with an established protocol and independent review.
