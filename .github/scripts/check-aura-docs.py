"""Check the local links, release number and repository URLs of the public Aura entry points."""
import re
from pathlib import Path
from urllib.parse import unquote, urlsplit

root = Path(__file__).resolve().parents[2]
files = ["README.md", "CHANGELOG.md", "docs/README.md", "CONTRIBUTING.md", "PRIVACY.md",
         "SECURITY.md", "docs/phase-4/releases.md", "TRANSLATING.md"]
version = re.search(r'^version = "([^"]+)"', (root / "Cargo.toml").read_text(), re.M)[1]
display = version.replace("-beta.", " Beta ")
errors = []
for name in files:
    page = root / name
    body = page.read_text()
    if name == "README.md" and display not in body:
        errors.append(f"{name} must mention {display}")
    if "github.com/RubiohOG/yt-music-by-rubioh" in body:
        errors.append(f"{name} still links to the old repository")
    links = re.findall(r'(?:\]\(|(?:href|src)=")([^"\s)]+)', body)
    for link in links:
        url = urlsplit(link)
        if url.scheme or url.netloc:
            continue
        target = (page.parent / unquote(url.path)).resolve() if url.path else page
        if not target.is_relative_to(root) or not target.exists():
            errors.append(f"{name} links to missing or external path {link}")
        elif url.fragment and target.suffix == ".md":
            headings = re.findall(r"^#+ (.+)$", target.read_text(), re.M)
            ids = {re.sub(r"[^\w -]", "", h.lower()).replace(" ", "-") for h in headings}
            if url.fragment not in ids:
                errors.append(f"{name} links to missing heading {link}")
if errors:
    raise SystemExit("\n".join(errors))
print(f"Checked {len(files)} documentation entry points for Aura {display}.")
