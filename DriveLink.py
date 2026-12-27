import os,sys,json,time,threading
from pathlib import Path
from urllib.parse import urlparse,parse_qs
import gdown
url,destination=sys.argv[1:3]
p=urlparse(url)
if p.scheme!="https" or p.hostname!="drive.google.com":raise ValueError("Use a Google Drive share link")
root=Path(destination)
root.mkdir(parents=True,exist_ok=True)
def report():
 while True:
  try:
   size=sum(f.stat().st_size for f in root.rglob("*") if f.is_file())
  except OSError:
   continue
  print(size,flush=True)
  time.sleep(.5)
threading.Thread(target=report,daemon=True).start()
try:
 kwargs=dict(url=url,output=str(root)+os.sep,quiet=True,use_cookies=False,resume=True,timeout=30,speed=float(sys.argv[3])*1024*1024 or None)
 if "/folders/" in p.path:gdown.download_folder(**kwargs)
 else:gdown.download(**kwargs)
 print(sum(f.stat().st_size for f in root.rglob("*") if f.is_file()),flush=True)
except Exception as e:
 print(str(e),file=sys.stderr)
 sys.exit(1)
