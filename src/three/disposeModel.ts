import { Mesh, SkinnedMesh, Texture, type Object3D } from 'three'

// Shared geometry, materials and textures must only be released once per model.
export function disposeModel(root: Object3D) {
  const resources = new Set<{ dispose(): void }>()
  root.traverse(object => {
    if (!(object instanceof Mesh)) return
    resources.add(object.geometry)
    if (object instanceof SkinnedMesh) resources.add(object.skeleton)
    const materials = Array.isArray(object.material) ? object.material : [object.material]
    for (const material of materials) {
      resources.add(material)
      for (const value of Object.values(material)) {
        if (value instanceof Texture) resources.add(value)
      }
    }
  })
  resources.forEach(resource => resource.dispose())
}
