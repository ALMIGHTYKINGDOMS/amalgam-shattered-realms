use super::{
    Vertex,
    buffer::{Buffer, DynamicBuffer},
    mesh::Mesh,
};
use std::ops::Range;

/// Represents a mesh that has been sent to the GPU.
pub struct SubModel<'a, V: Vertex> {
    pub vertex_range: Range<u32>,
    buf: &'a wgpu::Buffer,
    phantom_data: std::marker::PhantomData<V>,
}

impl<'a, V: Vertex> SubModel<'a, V> {
    pub(super) fn buf(&self) -> wgpu::BufferSlice<'a> {
        let start = self.vertex_range.start as wgpu::BufferAddress * V::STRIDE;
        let end = self.vertex_range.end as wgpu::BufferAddress * V::STRIDE;
        self.buf.slice(start..end)
    }

    #[expect(clippy::len_without_is_empty)]
    pub fn len(&self) -> u32 { self.vertex_range.end - self.vertex_range.start }
}

/// Represents a mesh that has been sent to the GPU.
pub struct Model<V: Vertex> {
    vbuf: Buffer<V>,
}

impl<V: Vertex> Model<V> {
    /// Returns None if the provided mesh is empty
    pub fn new(device: &wgpu::Device, mesh: &Mesh<V>) -> Option<Self> {
        if mesh.vertices().is_empty() {
            return None;
        }
        crate::memory_report::mesh_allocated(mesh.vertices().len() * V::STRIDE as usize);
        Some(Self {
            vbuf: Buffer::new(device, wgpu::BufferUsages::VERTEX, mesh.vertices()),
        })
    }

    /// Create a model with a slice of a portion of this model to send to the
    /// renderer.
    pub fn submodel(&self, vertex_range: Range<u32>) -> SubModel<'_, V> {
        SubModel {
            vertex_range,
            buf: self.buf(),
            phantom_data: std::marker::PhantomData,
        }
    }

    pub(super) fn buf(&self) -> &wgpu::Buffer { &self.vbuf.buf }

    #[expect(clippy::len_without_is_empty)]
    pub fn len(&self) -> usize { self.vbuf.len() }
}

impl<V: Vertex> Drop for Model<V> {
    fn drop(&mut self) {
        crate::memory_report::mesh_freed(self.vbuf.len() * V::STRIDE as usize);
    }
}

/// Represents a mesh that has been sent to the GPU.
pub struct DynamicModel<V: Vertex> {
    vbuf: DynamicBuffer<V>,
}

impl<V: Vertex> DynamicModel<V> {
    pub fn new(device: &wgpu::Device, size: usize) -> Self {
        crate::memory_report::mesh_allocated(size * V::STRIDE as usize);
        Self {
            vbuf: DynamicBuffer::new(device, size, wgpu::BufferUsages::VERTEX),
        }
    }

    pub fn update(&self, queue: &wgpu::Queue, mesh: &Mesh<V>, offset: usize) {
        self.vbuf.update(queue, mesh.vertices(), offset)
    }

    /// Create a model with a slice of a portion of this model to send to the
    /// renderer.
    pub fn submodel(&self, vertex_range: Range<u32>) -> SubModel<'_, V> {
        SubModel {
            vertex_range,
            buf: self.buf(),
            phantom_data: std::marker::PhantomData,
        }
    }

    pub fn buf(&self) -> &wgpu::Buffer { &self.vbuf.buf }

    #[expect(clippy::len_without_is_empty)]
    pub fn len(&self) -> usize { self.vbuf.len() }
}

impl<V: Vertex> Drop for DynamicModel<V> {
    fn drop(&mut self) {
        crate::memory_report::mesh_freed(self.vbuf.len() * V::STRIDE as usize);
    }
}
