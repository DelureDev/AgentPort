// Publishing or packing this multi-platform source tree is never a release operation.
// pack:native creates a clean, script-free, single-RID staging manifest instead.
throw new Error('Use npm run pack:native -- --binaries ABSOLUTE_DIRECTORY --notices FILE --rid RID --output DIRECTORY');
