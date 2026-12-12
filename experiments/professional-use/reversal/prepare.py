from pathlib import Path
import json
root = Path(__file__).resolve().parent
schedule = json.loads((root.parent/'schedule.json').read_bytes())
new = {}
for code, sequence in schedule.items():
    fresh = str(int(code)+20)
    new[fresh] = list(reversed(sequence))
    prompt = (root.parent/'prompts'/f'{code}.txt').read_text()
    (root/'prompts'/f'{fresh}.txt').write_text(prompt.replace(f'desk.py {code} ', f'desk.py {fresh} '))
(root/'schedule.json').write_text(json.dumps(new,indent=2)+'\n')
