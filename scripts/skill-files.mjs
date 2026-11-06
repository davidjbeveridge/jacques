import { lstatSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

// The stable descriptor pair plus regular files beneath the optional references tree.
export function skillFiles(root, name) {
  if (!/^[a-z][a-z0-9-]*$/.test(name)) throw new Error('Invalid skill name');
  const directory = join(root, 'skills', name);
  for (const path of [join(root, 'skills'), directory]) {
    const stat = lstatSync(path);
    if (stat.isSymbolicLink() || !stat.isDirectory()) throw new Error(`Expected regular skill directory: ${path}`);
  }
  const files = ['SKILL.md', 'jacques-skill.yaml'];
  const walk = (relativeDirectory) => {
    const absolute = join(directory, relativeDirectory);
    for (const entry of readdirSync(absolute, { withFileTypes: true })) {
      const relative = `${relativeDirectory}/${entry.name}`;
      const path = join(directory, relative);
      const stat = lstatSync(path);
      if (stat.isSymbolicLink()) throw new Error(`Symlink is not a skill input: ${path}`);
      if (stat.isDirectory()) walk(relative);
      else if (stat.isFile()) files.push(relative);
      else throw new Error(`Unsupported skill input: ${path}`);
    }
  };
  const refs = join(directory, 'references');
  const stat = lstatSync(refs, { throwIfNoEntry: false });
  if (stat) {
    if (stat.isSymbolicLink()) throw new Error(`Symlink is not a skill input: ${refs}`);
    if (stat.isDirectory()) walk('references');
    else throw new Error(`Unsupported skill input: ${refs}`);
  }
  for (const file of ['SKILL.md', 'jacques-skill.yaml']) {
    if (!lstatSync(join(directory, file)).isFile()) throw new Error(`Expected regular skill file: ${join(directory, file)}`);
  }
  return files.sort();
}
