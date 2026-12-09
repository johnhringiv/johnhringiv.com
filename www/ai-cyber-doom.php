<?php
require_once "includes/classes.php";

$page_info = PageInfo::fromDB('ai-cyber-doom');

include_once "includes/top.php";
?>
<div class="container blog-post pb-2">
    <article>
        <?php $page_info->renderFullHeader(); ?>

        <?php echo $page_info->html_description ?>

        <section>
            <h2 id="finding-a-flaw" class="fw-bolder mb-4 mt-5">
                <a href="#finding-a-flaw" class="text-reset text-decoration-none">Finding a Flaw Doesn't Create It</a>
            </h2>
            <p>
                The question often comes with a comparison attached: if we ban research that could help build bioweapons, why not this? I spend my days on the defensive side of this, building advanced tools for cyber defenders, so the question reads differently to me.
            </p>
            <p>
                My answer starts with a question: do oncologists cause cancer? A flaw in an algorithm or a piece of software exists whether or not anyone, human or AI, finds it. Encryption is believed to be secure based on our current understanding of mathematics. AI may make discoveries that change that understanding, and banning the research would be like banning a building inspector from checking whether a skyscraper will fall down. Cryptography research is how encryption is maintained.
            </p>
            <p>
                If a model found a practical break in an algorithm the world depends on, the algorithm wouldn't have become broken that day; it always was. The security we thought we had was partly an illusion. Someone may already know the flaw, and adversaries are already recording encrypted traffic to decrypt later. What discovery changes is who finds out first. When researchers find it in the open, they publish a paper, and a new standard and a migration follow. That's urgent and expensive, but the field has done it before. When an attacker finds it and keeps quiet, they read traffic nobody knows is exposed. Banning the research doesn't remove the flaw. It removes the inspection.
            </p>
            <p>
                The bioweapon comparison is the strongest form of the &ldquo;ban it&rdquo; argument, but its premise is off. Biology doesn't ban dual-use research either. The <a href="https://disarmament.unoda.org/biological-weapons/">Biological Weapons Convention</a> bans the weapons; research on dangerous pathogens continues under oversight. The real difference is what happens after a weakness is found. A weak cipher has a fix on the defender's side (a new standard, a software update, a migration), and publishing the weakness is what starts it. A pathogen has nothing like a patch you can push out to every person overnight, and countermeasures like vaccines take far longer to develop and deliver than the time it takes something to spread.
            </p>
            <aside class="callout">
                <p>A crypto flaw has a patch, at least for everything sent after the fix; traffic recorded before it stays exposed, which argues for migrating early rather than looking less. A pathogen has no patch at all. Disclosure in cryptography mostly helps defenders, while in biology it can mostly help attackers. That asymmetry is why the two are governed differently.</p>
            </aside>
            <p>
                Suppose that decades ago we had banned publishing weaknesses in encryption and kept using algorithms like DES and MD5. Both are breakable today by anyone motivated enough. The card number you type at an online checkout could be read by whoever shares your coffee shop's Wi-Fi, or by anyone along the route to the store. The same goes for bank logins, medical portals, work email, and private messages. Most of the digital services we use every day couldn't safely exist. The digital signatures that tell your computer an update really came from Microsoft or Apple could be forged, so an &ldquo;update&rdquo; could be anything. That last one already happened with MD5, which I'll come back to below.
            </p>
            <p>
                The US ran a version of this experiment in the 1990s, treating cryptography as a weapon, and it failed on its own terms. Strong encryption was regulated under munitions export rules, so software sold abroad was limited to deliberately weak &ldquo;export-grade&rdquo; encryption, such as the <a href="https://en.wikipedia.org/wiki/Export_of_cryptography_from_the_United_States">40-bit keys</a> in the international edition of Netscape's browser. Capable adversaries still had strong cryptography, since the math was already public. What the rules did was build weak encryption into the internet's plumbing, and it stayed there long after the rules were relaxed around 2000. In 2015, the <a href="https://blog.cryptographyengineering.com/2015/03/03/attack-of-week-freak-or-factoring-nsa/">FREAK</a> and <a href="https://weakdh.org/">Logjam</a> attacks showed that an attacker could force modern connections down to 1990s export-grade encryption and break it. Logjam worked against 8.4% of the top million HTTPS sites, and among the sites <a href="https://lwn.net/Articles/635494/">exposed to FREAK</a> was the NSA's own. The restrictions left everyone, Americans included, less secure for two decades. (The courts objected too. Researcher Daniel Bernstein <a href="https://www.eff.org/cases/bernstein-v-us-dept-justice">sued</a> after being told he needed permission to publish his own encryption code, and a federal court found the rules an unconstitutional prior restraint on speech.)
            </p>
            <p>
                Trust in an algorithm like AES comes from years of capable people trying and failing to break it. It's the main kind of evidence cryptography has. A lot of this research isn't trying to break anything. It's trying to prove a design is secure, or to measure how much margin it has. Work that sets out to prove an algorithm is sound sometimes finds the crack instead, and work that sets out to break one often ends up strengthening the case for it. Science doesn't tell you in advance which direction it will take you. A ban on research that might weaken encryption would also be a ban on the research that tells us it's strong. A model that helps cryptographers look harder is adding to that evidence, whichever way it comes out.
            </p>
            <p>
                On December&nbsp;2, 2026, NSA <a href="https://www.nsa.gov/Press-Room/Press-Releases-Statements/Press-Release-View/Article/4662430/nsa-advises-immediate-transition-to-post-quantum-cryptography-to-protect-nation/">said</a> that frontier AI companies had &ldquo;engaged with the U.S. government to responsibly disclose recent discoveries that impact the security of some cryptographic systems currently in use.&rdquo; The same day, a <a href="https://www.nsa.gov/Press-Room/Press-Releases-Statements/Press-Release-View/Article/4662453/joint-statement-from-oncd-nsa-and-cisa-on-recent-advances-in-cryptographic-and/">joint statement</a> from the National Cyber Director, NSA, and CISA said their assessment is that these advances &ldquo;do not present an immediate and widespread threat to that cryptography.&rdquo; Neither statement says which algorithms are affected or what was found. What we do know is how it played out. The people who found the problems told the people who could act on them, and the response was guidance to migrate faster. The labs that brought this to NSA acted as allies, and that's the case for America and its democratic allies leading AI development. When they're at the frontier, discoveries like these go to the people who can fix them.
            </p>
        </section>

        <section>
            <h2 id="defenders-adapt" class="fw-bolder mb-4 mt-5">
                <a href="#defenders-adapt" class="text-reset text-decoration-none">Every Break Has Forced a Better Defense</a>
            </h2>
            <p>
                The fear behind that question assumes a static target, where the attacker gets smarter and the defenses stay put. Cryptography is the cleanest counterexample, because its history is a record of people finding a standard's weaknesses, publishing them, and replacing it, mostly without the rest of the world noticing. The chart shows that cycle since the 1970s. You don't need to know the names to see the pattern. Each <span class="glyph-break">&times;</span> is a public break, each <span class="glyph-fix">&#9670;</span> is the standards world responding, and the list after the chart explains each one.
            </p>
            <div class="row">
                <figure class="col-lg-10 mx-auto text-center my-4 image-modal-content">
                    <img src="/img/blog/ai_cyber_doom/crypto-lanes.svg"
                         alt="Lane chart, one row per algorithm, from introduction to retirement. DES: 1977, cracked 1998, AES 2001, withdrawn 2005. MD5: 1992, collisions 2004, barred for signatures 2011, Flame forgery 2012. SHA-1: 1995, deprecated 2011, first collision 2017, retired 2030. RC4: 1987, TLS attacks 2013, banned in TLS 2015. RSA and ECC: 1977, post-quantum standards 2024, deprecated 2030, disallowed 2035, with no public break."
                         class="img-fluid rounded shadow-sm" width="900" height="536" loading="lazy">
                    <figcaption class="figure-caption text-center mt-2">Each lane runs from an algorithm's introduction to its retirement. SHA-1 was deprecated six years before its first public collision; MD5 was still trusted long enough for Flame to exploit it.</figcaption>
                </figure>
            </div>
            <ul>
                <li>
                    <strong>DES (encryption, 1977).</strong> The US government's standard encryption algorithm used a 56-bit key. In 1998 the EFF's purpose-built <a href="https://en.wikipedia.org/wiki/EFF_DES_cracker">Deep Crack</a> machine recovered a DES key in 56 hours. AES replaced it in 2001, and NIST <a href="https://csrc.nist.gov/news/2005/withdrawal-of-fips-46-3-fips-74-and-fips-81">withdrew the DES standard</a> in 2005 because it &ldquo;no longer provides the security that is needed.&rdquo;
                </li>
                <li>
                    <strong>MD5 (hashing, <a href="https://www.rfc-editor.org/rfc/rfc1321">1992</a>).</strong> Researchers published practical MD5 collisions in 2004, and the IETF formally said it should not be used for digital signatures in <a href="https://www.rfc-editor.org/rfc/rfc6151">RFC&nbsp;6151</a>. It also shows the cost of moving slowly. The Flame malware used an MD5 collision to forge a Microsoft code-signing certificate, and Microsoft <a href="https://msrc.microsoft.com/blog/2012/06/flame-malware-collision-attack-explained/">revoked the affected certificate authorities</a> in 2012.
                </li>
                <li>
                    <strong>SHA-1 (hashing, <a href="https://nvlpubs.nist.gov/nistpubs/Legacy/FIPS/fipspub180-1.pdf">1995</a>).</strong> NIST deprecated SHA-1 in 2011 and disallowed it for digital signatures in 2013, after theoretical attacks were published. The first actual collision, <a href="https://security.googleblog.com/2017/02/announcing-first-sha1-collision.html">SHAttered</a>, came from Google and CWI in 2017. The deprecation came years before the public break, so the process got ahead of the attack. NIST has <a href="https://www.nist.gov/news-events/news/2022/12/nist-retires-sha-1-cryptographic-algorithm">set December 31, 2030</a> to finish removing it.
                </li>
                <li>
                    <strong>RC4 (encryption, 1987).</strong> After a series of published biases in the cipher, the IETF prohibited RC4 in every version of TLS in <a href="https://www.rfc-editor.org/rfc/rfc7465">RFC&nbsp;7465</a> (2015).
                </li>
                <li>
                    <strong>RSA and elliptic curves (public-key, 1977 and 1985).</strong> This one is happening now, and no break has been made public. A large enough quantum computer would break today's public-key algorithms, so NIST published its first post-quantum standards (<a href="https://www.nist.gov/news-events/news/2024/08/nist-releases-first-3-finalized-post-quantum-encryption-standards">FIPS 203, 204, and 205</a>) in August 2024. Its <a href="https://csrc.nist.gov/pubs/ir/8547/final">final transition plan</a>, published in October 2026, deprecates quantum-vulnerable public-key algorithms after 2030 and disallows them after 2035. The motivation includes &ldquo;harvest now, decrypt later,&rdquo; where an adversary records encrypted traffic today hoping to read it once the math catches up.
                </li>
            </ul>
            <p>
                The process is still running, and recent history shows what it looks like up close. In 2016 NIST <a href="https://csrc.nist.gov/Projects/Post-Quantum-Cryptography/Call-for-Proposals">opened a public competition</a> for post-quantum algorithms and received <a href="https://csrc.nist.gov/projects/post-quantum-cryptography/post-quantum-cryptography-standardization/round-1-submissions">69 first-round candidates</a>. Then cryptographers around the world spent years trying to break them. In 2022 one researcher broke Rainbow, a finalist signature scheme, in <a href="https://eprint.iacr.org/2022/214">about 53 hours on a laptop</a>. Months later, two others broke SIKE, a fourth-round candidate, in <a href="https://eprint.iacr.org/2022/975">about an hour on a single processor core</a>. Neither was standardized. That's the process working. The breaks happened in public, before anyone depended on those algorithms.
            </p>
            <p>
                The pattern repeats: weakness is found or anticipated, a replacement is standardized, and the field migrates. It's slow and uneven, and the stragglers get hurt (Flame is the example). But it's the opposite of a static target. The post-quantum migration in particular is defenders responding to a threat years before it arrives.
            </p>
            <p>
                This cycle predates computers by about two thousand years. Julius Caesar hid messages by <a href="https://www.britannica.com/topic/Caesar-cipher">shifting each letter three places</a>. Around 850&nbsp;CE, al-Kindi wrote the first known treatise on breaking ciphers like that, <a href="https://simonsingh.net/media/articles/maths-and-science/arab-code-breakers">using letter frequencies</a>. Cipher makers answered with ciphers that switch between alphabets, like the Vigenère cipher, nicknamed &ldquo;the unbreakable cipher&rdquo; until Friedrich Kasiski <a href="https://www.britannica.com/topic/Vigenere-cipher">published an attack</a> in 1863. Polish mathematicians led by Marian Rejewski <a href="https://www.nsa.gov/Press-Room/Digital-Media-Center/Biographies/Biography-View-Page/Article/1621548/marian-rejewski/">broke the German Enigma machine</a> in 1932 and shared their methods with Britain and France in 1939. When the Germans tightened their procedures in 1940, Alan Turing and Gordon Welchman's <a href="https://www.britannica.com/topic/Bombe">bombe</a> at Bletchley Park broke the wartime versions.
            </p>
            <p>
                The path from Caesar's shift to the ciphers protecting your bank account is two thousand years of people finding ways to break the last generation. The ciphers we rely on today are better because of all those breaks.
            </p>

            <h3 id="following-the-advice" class="fw-bolder mb-3 mt-4">
                <a href="#following-the-advice" class="text-reset text-decoration-none">Following the Current Advice Is Real Work, but Not Hard</a>
            </h3>
            <p>
                Alongside the December warning, NSA published a short advisory, <a href="https://media.defense.gov/2026/Dec/01/2004039413/-1/-1/0/CSA_Immediate_Actions_Push_Toward_PQC.PDF">Immediate Actions to Push Toward Post-Quantum</a>. It's written for national security systems, but the steps apply to anyone: inventory where you use cryptography, move TLS to version 1.3 with post-quantum settings, stand up post-quantum certificate authorities, reissue certificates and re-sign software, update products to turn on post-quantum algorithms, and isolate and monitor whatever can't be upgraded yet.
            </p>
            <p>
                Some of that is real work. A complete inventory of where a large organization uses cryptography takes time, and firmware signatures and hardware roots of trust can be hard or impossible to change once a device ships. But the step that protects data against &ldquo;harvest now, decrypt later&rdquo; is the key exchange, and for most organizations that's the easy part. In the advisory's words, updating TLS servers &ldquo;often delivers immediate risk reduction through configuration changes without waiting on major redesigns and without significant vendor dependencies.&rdquo; Signatures are less urgent for recorded traffic. A signature broken in the future can only fool connections made after the break, while a weak key exchange exposes everything an adversary recorded before it.
            </p>
            <aside class="callout">
                <p>
                    <strong>Example: this site.</strong> Every hop is already post-quantum. Browsers reach Cloudflare over TLS&nbsp;1.3 using <code>X25519MLKEM768</code>, a hybrid of a classical elliptic-curve exchange and the ML-KEM standard, so an attacker would have to break both. When I tested the hop from Cloudflare to <a href="/secure-scalable-home-web-hosting">the HAProxy server in my house</a>, it negotiated the same hybrid. I didn't change anything to get there; it's simply what a modern stack does. pfSense's HAProxy is built on a recent OpenSSL that offers the hybrid by default, and a routine update process kept it current. The certificates are still classical RSA, since public certificate authorities don't issue post-quantum ones for websites yet (Let's Encrypt <a href="https://letsencrypt.org/2026/06/03/pq-certs.html">is targeting 2027</a>). When they do, switching should be a quick fix. This follows NSA's direction, not CNSA&nbsp;2.0, its stricter standard for national security systems, which a personal blog doesn't need to meet.
                </p>
            </aside>
            <p>
                If you're on a modern stack, there may not be much to do today, and the next steps should be small. If you're running legacy technology, the wise adjustment is to get good at changing things quickly rather than waiting for the perfect algorithm. NSA's press release lists it as a priority to &ldquo;ensure systems support cryptographic agility.&rdquo; In practice, agility comes from CI/CD pipelines that can ship a change in hours, test suites good enough that you trust those changes, and infrastructure as code, so a new setting rolls out everywhere at once instead of box by box. The same machinery is what lets you patch quickly, which matters more every year as the time between disclosure and exploitation <a href="https://cloud.google.com/blog/topics/threat-intelligence/time-to-exploit-trends-2023">keeps shrinking</a>, so the investment pays off twice. An organization that can do that will absorb this migration and the next one.
            </p>

            <h3 id="raising-the-bar" class="fw-bolder mb-3 mt-4">
                <a href="#raising-the-bar" class="text-reset text-decoration-none">Security Is Built on a Bar That Keeps Rising</a>
            </h3>
            <p>
                Cryptography isn't special here. Security has always been people, process, and technology applying the science, and the doom scenarios model only the technology, an AI against software. They leave out the standards bodies, the disclosure norms, the analysts, and the patch pipelines, which are most of how defense works. The whole industry is built on meeting standards that keep moving, and raising the bar each time they do. The IETF formally <a href="https://www.rfc-editor.org/rfc/rfc8996">deprecated TLS 1.0 and 1.1</a> in 2021, in part because they depend on SHA-1. NIST <a href="https://www.nist.gov/news-events/news/2024/02/nist-releases-version-20-landmark-cybersecurity-framework">released version 2.0 of its Cybersecurity Framework</a> in 2024, adding governance as a core function. Compliance regimes get new versions, threat models get rewritten after every major incident, and controls that passed an audit a few years ago often wouldn't pass today. Day to day, defenders patch, segment networks, rotate credentials, retire old systems, and increasingly use the same AI tools attackers do.
            </p>
            <p>
                Yes, AI is forcing us to change, and admittedly the pace is faster than most of us in the industry would prefer. Exploits arrive sooner, so defensive tools now have to change every few months. But change itself isn't new to us. It's the status quo. Any argument that ends in &ldquo;and then the AI wins&rdquo; has to explain why only one side gets the new capability, and why an industry that has always raised the bar would stop now.
            </p>
        </section>

        <section>
            <h2 id="physical-reality" class="fw-bolder mb-4 mt-5">
                <a href="#physical-reality" class="text-reset text-decoration-none">Critical Systems Have Physics on Their Side</a>
            </h2>
            <p>
                The encryption debate is one version of a bigger story, in which AI gets good enough at hacking to take down the grid, poison the water, or otherwise end the world through a keyboard. That story breaks down in two more places: the physical systems it targets, and the chain of steps an attack has to complete to reach them.
            </p>
            <p>
                The scenarios treat a power grid or a chemical plant as if it were a website: get in, flip the switch, catastrophe. Real critical infrastructure is built on the assumption that the control system will eventually fail, whether from a bug, a bad sensor, an operator mistake, or an attacker. So the dangerous failures are guarded by layers that don't depend on the control software: relays that trip breakers based on local measurements on the grid, separate safety instrumented systems in process plants, and at the bottom, purely mechanical protections like relief valves that open on pressure alone. You can't phish a spring.
            </p>
            <div class="row">
                <figure class="col-lg-10 mx-auto text-center my-4 image-modal-content">
                    <img src="/img/blog/ai_cyber_doom/physical-layers.svg"
                         alt="Diagram of stacked layers from top to bottom: business network, control system, safety instrumented system, mechanical protection, and the physical process. The top three are marked reachable by software; mechanical protection is marked no software to attack. Lines show the Ukraine 2015 grid attack reaching the control system, the Triton 2017 plant attack reaching the safety system, and Stuxnet in 2010 reaching the physical process at one facility."
                         class="img-fluid rounded shadow-sm" width="860" height="458" loading="lazy">
                    <figcaption class="figure-caption text-center mt-2">Dots mark how far each attack got; Stuxnet is the one that reached physical equipment, at a single facility. Simplified; layer names follow a process plant. Grid protection relays run their own firmware, and Industroyer <a href="https://attack.mitre.org/software/S0604/">included a tool</a> to knock some of them offline, so on the grid the software-reachable layers go deeper.</figcaption>
                </figure>
            </div>
            <h3 id="physical-attacks" class="fw-bolder mb-3 mt-4">
                <a href="#physical-attacks" class="text-reset text-decoration-none">Cyberattacks on Critical Infrastructure Cause Damage, Not Doom</a>
            </h3>
            <p>
                Cyberattacks with physical effects are real, and three cases come up whenever this argument does. The diagram above shows how far two of them got.
            </p>
            <p>
                <strong>Ukraine</strong> has the best-documented grid attacks. In December 2015, attackers cut power to about 225,000 customers. The <a href="https://www.cisa.gov/news-events/ics-alerts/ir-alert-h-16-056-01">CISA alert</a> and the <a href="https://nsarchive.gwu.edu/sites/default/files/documents/3891751/SANS-and-Electricity-Information-Sharing-and.pdf">E-ISAC/SANS analysis</a> describe attackers who had been inside the networks for six months or more, who opened breakers remotely and wiped workstations to slow recovery. The utilities moved to manual operations and restored service after an outage window the analysis describes as several hours. That was a serious incident, and the attackers were a capable state team. People drove to substations and closed the breakers by hand. A year later, attackers returned with malware purpose-built for grid equipment, which ESET named <a href="https://www.welivesecurity.com/2022/06/13/industroyer-cyber-weapon-brought-down-power-grid/">Industroyer</a>, and cut power to parts of Kyiv for about an hour.
            </p>
            <p>
                <strong>Stuxnet</strong> reprogrammed Siemens controllers driving uranium-enrichment centrifuges at Iran's Natanz plant, and was <a href="https://spectrum.ieee.org/the-real-story-of-stuxnet">publicly discovered in 2010</a>. The Institute for Science and International Security <a href="https://isis-online.org/isis-reports/detail/stuxnet-malware-and-natanz-update-of-isis-december-22-2010-reportsupa-href1/">estimated</a> it may have destroyed about 1,000 centrifuges. This is the case where damage got through, and it took a state program built around one facility's specific equipment to do it.
            </p>
            <p>
                <strong>Triton</strong> came closest to the doom scenario. In 2017, attackers went after the Schneider Electric Triconex <em>safety instrumented systems</em> at a petrochemical plant in the Middle East, the exact layer that is supposed to stop a process from becoming dangerous. The US Treasury <a href="https://home.treasury.gov/news/press-releases/sm1162">sanctioned a Russian government research institute</a> for building the tools. The attackers had reached the safety controllers, and what gave them away was their own mistake. The controllers failed a validation check and <a href="https://cloud.google.com/blog/topics/threat-intelligence/attackers-deploy-new-ics-attack-framework-triton">tripped the plant into a safe shutdown</a>, and investigators were moderately confident the attackers caused it by accident. That's closer to luck than design. Safety systems can be beaten, so critical systems have to be designed to survive their automation being compromised. Plant engineers worked that way long before AI. Triton tested that, and the design held twice over. The compromised safety controllers failed toward shutdown, and the mechanical layer underneath them, the relief valves, has no software to compromise.
            </p>
            <p>
                These cases prove that cyberattacks can cause physical damage. They don't show a path from there to ending the world. AI will shorten how long attacks like these take to build. It doesn't change the other two facts: each one was local, and each one was recoverable. Both come from that same design principle, and faster, cheaper attacks only raise the stakes for keeping it.
            </p>
        </section>

        <section>
            <h2 id="hacking-is-a-chain" class="fw-bolder mb-4 mt-5">
                <a href="#hacking-is-a-chain" class="text-reset text-decoration-none">Hacking Is a Chain, and Every Link Can Break</a>
            </h2>
            <p>
                The doom scenarios talk about &ldquo;hacking&rdquo; as a single capability that a model either has or doesn't. Real intrusions are a sequence: get initial access, stay in, escalate privileges, move laterally, find the systems that matter, understand them well enough to do damage, and act without getting caught. Frameworks like <a href="https://attack.mitre.org/">MITRE ATT&amp;CK</a> exist because each of those stages is a separate set of techniques, and each one is a separate chance for a defender to notice.
            </p>
            <p>
                This is the part of the scenario I work on. My day job is defending a large enterprise: I built CATCH, the user and entity behavior analytics tool that factors into roughly 40% of confirmed detections at MassMutual, and I now lead SPARTA, a program for autonomous zero-day discovery and patching.
            </p>
            <p>
                A defender doesn't need to stop every link, only one, and real defenses are built as overlapping layers so that each link runs into more than one of them. I can't go into specifics from work, but the general picture looks like this:
            </p>
            <ul>
                <li><strong>Ingress security</strong> works on the first link: filtering email and web traffic, keeping internet-facing systems patched, and requiring multi-factor authentication. It stops most attempts but not all, so nothing else is designed on the assumption that it's perfect.</li>
                <li><strong>Least privilege</strong> limits what a foothold is worth. If a phished account or a compromised laptop can only reach what that person needs for their job, the attacker gets very little and has to escalate, and every escalation is another chance to be noticed.</li>
                <li><strong>Defense in depth</strong> puts another control in front of each next step: segmentation between networks, endpoint protection, hardened configurations, and separate credentials for administrative work.</li>
                <li><strong>Detection</strong> runs across the whole chain. Tools like CATCH are built around the fact that an attacker who gets in still has to act unlike the legitimate user: log in at unusual times or from unusual places, touch systems that person never touches, move data in unusual ways. The tools flag it; analysts investigate and confirm it.</li>
            </ul>
            <div class="row">
                <figure class="col-lg-10 mx-auto text-center my-4 image-modal-content">
                    <img src="/img/blog/ai_cyber_doom/defense-layers.svg"
                         alt="Diagram. Across the top, the attacker's steps: get in, escalate, move laterally, reach target, act. Below, the defensive layers and the steps they cover: ingress security (filtering, patching, MFA) at getting in; least privilege from escalation through acting; defense in depth across every step; detection across every step. Caption: the attacker has to get past all of them, in order; the defender needs one to hold, and someone to act in time."
                         class="img-fluid rounded shadow-sm" width="860" height="376" loading="lazy">
                    <figcaption class="figure-caption text-center mt-2">The attacker has to get past all of them, in order. The defender needs one to hold, and someone to act in time.</figcaption>
                </figure>
            </div>
            <p>
                The layers work because they stack. Each one is imperfect on its own, but an attacker has to get past all of them in sequence, usually without tripping detection at any step, while the defender needs one layer to hold and someone to act on it in time. AI can make each step cheaper, but it doesn't remove any of them.
            </p>
            <p>
                The targets are also not uniform. Critical infrastructure is run by many different operators on a mix of vendors, firmware versions, and decades-old equipment, configured in ways that are often only documented in the heads of the people who run them. An attack that works on one plant usually has to be rebuilt for the next. It's a big part of why &ldquo;one AI takes down everything at once&rdquo; doesn't match how these systems are built.
            </p>
            <h3 id="cheaper-not-new" class="fw-bolder mb-3 mt-4">
                <a href="#cheaper-not-new" class="text-reset text-decoration-none">AI Makes Attacks Cheaper, Not New</a>
            </h3>
            <p>
                Finding vulnerabilities is the link AI is getting better at, and the reasons are mostly mundane. Bug hunting is largely a search problem: read a lot of code, notice something that looks like a known class of mistake, and write a test that proves it. A model reads code faster than any person, doesn't get tired on the ten-thousandth function, runs many copies in parallel, and costs little per attempt (in the <a href="https://www.darpa.mil/news/2025/aixcc-results">DARPA competition</a> below, about $152 per competition task). That lowers both the cost and the skill needed. Work that used to take an experienced researcher weeks can now be attempted by someone with far less expertise, many times over.
            </p>
            <p>
                What it doesn't do is create a new kind of threat. Every attack in this post, and every step in the doom scenarios, is something a skilled human team could already do: find a memory-safety bug, write the exploit, phish an engineer, move through a network, reprogram a controller. Stuxnet and Triton were built by people. AI changes the economics, meaning more attempts, by more people, faster. That's the change defenders have to plan for. More attempts also means more alerts than analysts can read, which is why triage and containment have to be automated too (more below). But it's more volume and speed against the same chain, with the same links where an attack can be stopped.
            </p>
        </section>

        <section>
            <h2 id="counterarguments" class="fw-bolder mb-4 mt-5">
                <a href="#counterarguments" class="text-reset text-decoration-none">The Strongest Objections Have Real Answers</a>
            </h2>
            <p>
                There are good arguments on the other side. Two of them, the bioweapon comparison and attacks on critical infrastructure, came up above. These are the other two I think are strongest.
            </p>

            <h3 id="monoculture" class="fw-bolder mb-3 mt-4">
                <a href="#monoculture" class="text-reset text-decoration-none">Shared Software Is the Real Systemic Risk</a>
            </h3>
            <p>
                The best evidence for correlated, worldwide failure isn't an attack at all. On July 19, 2024, a faulty CrowdStrike update crashed Windows machines across airlines, hospitals, and banks. Microsoft <a href="https://blogs.microsoft.com/blog/2024/07/20/helping-our-customers-through-the-crowdstrike-outage/">estimated</a> it affected 8.5 million devices, &ldquo;less than one percent of all Windows machines.&rdquo;
            </p>
            <p>
                It also cuts against something I said <a href="#hacking-is-a-chain">above</a>. Industrial plants are diverse, but the IT layer underneath much of the economy is not. When much of the world runs the same software with the same privileges, one bad update or one good exploit has a blast radius no single intrusion could. That monoculture is where the systemic risk lives, and it's fair to ask whether AI makes it worse by making bugs in widely deployed software easier to find.
            </p>
            <p>
                My answer is that AI changes the odds of finding those bugs on both sides, and the vendors whose software runs everywhere have the source code, the most access, and the deepest pockets to look first. Whether they do is the &ldquo;if&rdquo; I come back to in my prediction.
            </p>
            <p>
                The weak spot is open source that nobody is paid to maintain. When the <a href="https://en.wikipedia.org/wiki/XZ_Utils_backdoor">XZ Utils backdoor</a> was found in 2024, the compression library at its center had been kept going for years largely by one volunteer, and an attacker spent two years earning his trust. That code has no vendor with deep pockets. We should treat it like the common infrastructure it is and fund its maintenance, the way Germany's <a href="https://www.sovereign.tech/">Sovereign Tech Agency</a> already does.
            </p>
            <p>
                Attackers have already used the monoculture on purpose. In 2017, NotPetya spread through a hijacked update to a Ukrainian accounting program and went worldwide; the White House <a href="https://trumpwhitehouse.archives.gov/briefings-statements/statement-press-secretary-25/">called it</a> &ldquo;the most destructive and costly cyber-attack in history,&rdquo; with billions of dollars in damage. Both NotPetya and CrowdStrike were recovered from. CrowdStrike's recovery was fast. By the company's <a href="https://www.crowdstrike.com/en-us/blog/statement-on-falcon-content-update-for-windows-hosts/">own count</a>, about 99% of affected Windows sensors were back online ten days later, and its <a href="https://www.crowdstrike.com/wp-content/uploads/2024/08/Executive-Summary_Root-Cause-Analysis_Channel-File-291.pdf">root-cause summary</a> lists what changed: updates now pass through successive deployment rings before reaching production, and customers got more control over when updates land. My colleague Paul Shearer puts the principle well: &ldquo;All machines malfunction, and the blast radius of machine malfunction must always be limited&rdquo; (<a href="https://shearerp.substack.com/p/keeping-ai-under-control-is-a-manageable">his essay</a> applies it to AI agents themselves). The lesson is to limit blast radius, stage rollouts, and plan for recovery, which is an argument for investing in resilience. Neither incident looks like an extinction mechanism.
            </p>

            <h3 id="speed" class="fw-bolder mb-3 mt-4">
                <a href="#speed" class="text-reset text-decoration-none">Faster Exploitation Forces Faster Patching</a>
            </h3>
            <p>
                The speed argument is real. Mandiant measures time-to-exploit, the average time it takes attackers to exploit a vulnerability, before or after a patch is released. It <a href="https://cloud.google.com/blog/topics/threat-intelligence/time-to-exploit-trends-2023">fell from 63 days in 2018&ndash;2019 to 32 days in 2021&ndash;2022 and to an average of five days in 2023</a> (excluding 15 outliers out of 138; with them included, the average is 47 days), and 70% of the exploited vulnerabilities they tracked in 2023 were zero-days. If AI compresses that further while patching stays a monthly human process, defenders lose the race by default.
            </p>
            <p>
                That's why the defense is automating. In DARPA's <a href="https://www.darpa.mil/news/2025/aixcc-results">AI Cyber Challenge</a> final in August 2025, autonomous systems found 54 of the 63 synthetic vulnerabilities planted in the challenge code and patched 43 of them, and found 18 real vulnerabilities in open-source projects along the way, at an average of about $152 per competition task. This is the work SPARTA does, finding zero-days and writing the patches before someone else finds them. For the 70% that are zero-days, faster patching alone can't help, because there's nothing to patch until someone finds the flaw. The answer there is finding it first, plus the layers above for the ones nobody finds in time. Finding the fix is only half of it, though. A patch still has to be reviewed, tested, and deployed, and in most organizations that's where the time goes, in change windows, approvals, and manual testing because nobody trusts the automated tests. Automated discovery pays off only when the process behind it can ship as fast as the tools can find. The same goes for response: if an AI-driven intrusion moves at machine speed, the detection and containment on the other side have to be automated too, and that's where security operations is heading.
            </p>
            <p>
                Firms that survive adapt. I work at a life insurance company that <a href="https://www.businesswire.com/news/home/20260515578567/en/">turned 175 this year</a>, developing autonomous zero-day discovery and patching, and agentic workflows for security operations and software development. Sure, not every firm is making the investment in its future that we are, but broadly speaking, defenders across the US economy are rising to the challenge, as they have for decades. The speed argument is a case for automating defense, not waving the white flag.
            </p>
        </section>

        <section>
            <h2 id="the-storm" class="fw-bolder mb-4 mt-5">
                <a href="#the-storm" class="text-reset text-decoration-none">This Storm Will Be Long, but It Will Pass</a>
            </h2>
            <p>
                AI-assisted attacks won't be painless. Serious, costly incidents are plausible and some are likely: ransomware that shuts down hospitals, regional outages lasting days instead of hours, a break in a widely used algorithm that forces a rushed migration while unmigrated systems are exposed. Those are catastrophic for the people affected and expensive for everyone else. All three have already happened, without AI. In 2017 the WannaCry ransomware forced <a href="https://www.nao.org.uk/reports/investigation-wannacry-cyber-attack-and-the-nhs/">thousands of appointments and operations</a> to be cancelled across England's NHS. In 2021 a ransomware attack shut down Colonial Pipeline, the main fuel line to the US East Coast, for <a href="https://www.energy.gov/ceser/colonial-pipeline-cyber-incident">nearly a week</a>, and gas stations ran dry. In 2012 Flame turned MD5, an algorithm known to be broken for years, into a forged Microsoft certificate and an emergency revocation. The world absorbed and recovered from each one. That difference, between catastrophic but recoverable and existential, is where the doom scenarios go wrong.
            </p>
            <p>
                My prediction is that cybersecurity is heading into a storm, and it won't be a short one. The volume was already climbing before AI arrived. Published vulnerabilities (CVEs) went from <a href="https://www.infosecurity-magazine.com/news/total-cves-record/">just over 14,000 in 2017</a> to a <a href="https://www.thestack.technology/cves-in-2025-analysis/">record 48,185 in 2025</a>. AI-assisted discovery adds to a pile that was already growing faster than most organizations can fix it, and the backlog sitting in today's code is about to be found, by defenders and attackers both. The next few years will be expensive and uncomfortable for a lot of security teams, mine included. But storms pass, and this one has a clear way out.
            </p>
            <ul>
                <li><strong>The backlog shrinks.</strong> AI is making it affordable to find most exploitable bugs, not just the ones someone happens to look for. The flaws hiding in code that already exists are a finite pool, and I expect AI-assisted discovery to drain it. The same tools can check new code before it ships, so fewer new bugs make it into the pool in the first place. That only happens if developers spend the care and money to point these tools at their own code before attackers do. That &ldquo;if&rdquo; is the whole game.</li>
                <li><strong>Insecure technology gets replaced.</strong> This isn't limited to cryptography. The same way DES and MD5 were retired, every kind of software that can't be made safe will be swapped for something that can: legacy applications, unsupported operating systems, old network gear and its firmware, outdated protocols, and the abandoned open-source libraries buried in everyone's dependencies. The post-quantum migration is that process running on a deadline; the rest will be driven by the flaws AI finds.</li>
                <li><strong>Organizations adjust.</strong> Enterprises are already changing their risk posture, policies, and procedures, and this month's advisories are pushing them to move faster.</li>
                <li><strong>Proven safety spreads.</strong> The shift toward components that are safe by construction rather than safe by testing will continue and likely speed up: memory-safe languages like Rust, which NSA and CISA <a href="https://www.cisa.gov/resources-tools/resources/memory-safe-languages-reducing-vulnerabilities-modern-software-development">urge software makers to adopt</a>, and formal verification for the most critical, foundational components. That second one is already practical. Machine-checked code from MIT's Fiat Cryptography project <a href="https://news.mit.edu/2019/fiat-cryptography-chrome-android-0617">runs inside Chrome's encryption</a>. It now reaches post-quantum code too. In <a href="https://github.com/pq-code-package/mlkem-native">mlkem-native</a>, an open-source ML-KEM implementation that AWS's cryptography library <a href="https://aws.amazon.com/blogs/security/make-post-quantum-cryptography-updates-routine-with-aws-lc/">imports unchanged</a>, all of its Arm and x86-64 assembly is machine-checked to be functionally correct, memory-safe, and constant-time. I saw a talk walking through those proofs at re:Invent this year, and the striking part is that they check the compiled machine code, not just the source.</li>
            </ul>
            <p>
                The one thing that would change this picture is a capability jump that only one side has: a system that could carry an intrusion through every link of the chain on its own, against many targets, faster than anyone could respond. I don't see that from where I sit. If it comes, the answer is to keep America and its democratic allies at the front of AI development, so the people defending their systems get that capability first.
            </p>
            <p>
                The policy argument follows from that. Banning AI from cryptographic or security research would leave the flaws in place and only take away the people looking for them, and only on our side: a ban would bind our researchers, not our adversaries'. The way through is the way it has always been done: look hard, publish what you find, and fix it.
            </p>
            <p>
                AI changes the technology. The people and the process still decide how this goes.
            </p>
            <p>
                The end state is one where every technology company is a security company. AI is driving the cost of building software down fast, so the number of features you ship stops being what sets you apart. What matters is whether you can deliver them securely.
            </p>
        </section>
    </article>
</div>

<?php include "includes/image_modal.php"; ?>
<?php include "includes/footer.php"; ?>
