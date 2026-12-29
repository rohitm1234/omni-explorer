import os
import sys
import re
import threading
import time
from pathlib import Path
from urllib.parse import parse_qs, urlsplit

import gdown
import requests
from bs4 import BeautifulSoup
from gdown.download import _sanitize_filename

lookup_only = sys.argv[1] == "--name"
url = sys.argv[2] if lookup_only else sys.argv[1]
parts = urlsplit(url)
if parts.scheme != "https" or parts.netloc != "drive.google.com":
    raise ValueError("Use a Google Drive share link")



def size():
    return sum(file.stat().st_size for file in root.rglob("*") if file.is_file())

def report():
    while True:
        try:
            print(size(), flush=True)
        except OSError:
            pass
        time.sleep(0.5)

def preview_name():
    match = re.search(r"/(?:d|folders)/([\w-]+)(?:/|$)", parts.path)
    file_id = match[1] if match else parse_qs(parts.query).get("id", [""])[0]
    if not re.fullmatch(r"[\w-]{10,200}", file_id):
        return ""
    path = f"/drive/folders/{file_id}" if "/folders/" in parts.path else f"/file/d/{file_id}/view"
    preview = parts._replace(path=path, fragment="").geturl()
    try:
        with requests.get(
            preview,
            timeout=15, stream=True, allow_redirects=False,
        ) as response:
            if response.status_code != 200 or "text/html" not in response.headers.get("Content-Type", ""):
                return ""
            title = BeautifulSoup(response.raw.read(256 * 1024, decode_content=True), "html.parser").title
            return title.get_text().removesuffix(" - Google Drive") if title and title.get_text().endswith(" - Google Drive") else ""
    except requests.RequestException:
        return ""

if lookup_only:
    title = preview_name() or parse_qs(parts.fragment).get("omni-name", [""])[0]
    sys.stdout.buffer.write(title.encode("utf-8"))
    sys.exit(0)

root = Path(sys.argv[2])
root.mkdir(parents=True, exist_ok=True)
threading.Thread(target=report, daemon=True).start()
try:
    kwargs = dict(
        url=parts._replace(fragment="").geturl(),
        output=str(root) + os.sep,
        quiet=True,
        use_cookies=False,
        resume=True,
        timeout=30,
        speed=float(sys.argv[3]) * 1024 * 1024 or None,
    )
    if "/folders/" in parts.path:
        gdown.download_folder(**kwargs)
    else:
        name = parse_qs(parts.fragment).get("omni-name", [""])[0]
        downloaded = Path(gdown.download(**kwargs))
        if re.match(r"^(download|uc)(?:[?_]|$)", downloaded.name):
            name = preview_name() or name
            if not name:
                raise ValueError("Google withheld the file name. Open the file's folder in Drive and use its Omni download arrow.")
            named = root / _sanitize_filename(filename=name)
            if downloaded != named:
                downloaded.rename(named)
    now = time.time()
    for item in root.rglob("*"):
        os.utime(item, (now, now))
    print(size(), flush=True)
except Exception as error:
    print(str(error), file=sys.stderr)
    sys.exit(1)
