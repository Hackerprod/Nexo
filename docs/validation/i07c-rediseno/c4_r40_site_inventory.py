"""Reclassify frozen r39 sites without claiming projection as a cause."""
import json
from pathlib import Path

BASE = Path(__file__).parent
audit = json.loads((BASE / 'c4-r39-audit.json').read_text(encoding='utf-8'))
ablation_path = BASE / 'c4-r40-ablation.json'
ablation = json.loads(ablation_path.read_text(encoding='utf-8')) if ablation_path.exists() else None

mixed = ('D:W1_atomic_compound', 'D:W1a_without_later_assignment',
         'D:M2_partial_witness_chain', 'D:W2_no_retroactive_context',
         'M:F06', 'M:M2', 'M:O01', 'M:O03', 'M:O07', 'M:O08', 'M:w1')
rows = []
for row in audit['sites49']:
    item = {k: row[k] for k in ('id', 'projection', 'missing', 'extra', 'source_sha256')}
    if row['id'].startswith('RS1-') or row['id'] == 'M2-6':
        item['classification'] = 'STATUS_CONTINUATION_VERIFIED'
        item['owner'] = 'C4_RS1_candidate'
    elif row['id'] == 'W0-4':
        item['classification'] = 'MISSING_ASSIGNMENT_CONFLICT_UNPROVEN'
        item['owner'] = 'known'
    elif row['id'].startswith(('M2-', 'W1-', 'W1a-')):
        item['classification'] = 'RECURSIVE_EQUALITY_BOOK_LIMITATION_UNPROVEN_PER_SITE'
        item['owner'] = 'known'
    else:
        item['classification'] = 'EQUALITY_CONTINUATION_LIMITATION_UNPROVEN_PER_SITE'
        item['owner'] = 'known'
    if ablation:
        keys = ablation['by_id'].get(row['id'], [])
        persistent = [key for key in keys if ablation['rows'][key]['still_differs']]
        item['ablation'] = dict(variants=len(keys), still_differs=len(persistent),
                                persistent_keys=persistent)
        if item['owner'] == 'known' and keys:
            if persistent:
                item['classification'] = ('PERSISTS_WITHOUT_PROJECTION_RECURSIVE_EQUALITY_BOOK'
                                          if row['id'].startswith(('M2-', 'W1-', 'W1a-'))
                                          else 'PERSISTS_WITHOUT_PROJECTION_CAUSE_UNRESOLVED')
            else:
                item['classification'] = 'PROJECTION_NECESSARY_IN_ABLATION_CAUSE_UNRESOLVED'
    rows.append(item)
contract = {}
for key in mixed:
    item = audit['contract'][key]
    contract[key] = dict(source=item['source'], source_sha256=item['source_sha256'],
                         expected=item['oracle'] or item['expected'], c3=item['c3'],
                         owner='known', future_design='C6_or_later_unassigned')
out = dict(schema='c4-r40-site-inventory-v1', source='c4-r39-audit.json',
           ablation_b40=dict(variants_without_projection=124,
                             still_differ_non_e0103=87,
                             interpretation='projection alone is not a causal discriminator'),
           ablation_r40=(dict(variants=ablation['variants'], modeled=ablation['modeled'],
                             still_differ=ablation['still_differ']) if ablation else None),
           sites49=rows, mixed_contract11=contract)
(BASE / 'c4-r40-site-inventory.json').write_text(
    json.dumps(out, ensure_ascii=False, indent=2)+'\n', encoding='utf-8')
print('sites', len(rows), 'mixed contract', len(contract))
