/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */

use std::collections::HashMap;
use std::collections::HashSet;
use std::collections::VecDeque;
use std::hash::Hash;

pub type GraphNode<N, ID = N> = (N, Vec<GraphEdge<ID>>);

#[derive(Debug, PartialEq, Eq, Clone, Copy, Hash)]
pub struct GraphEdge<N> {
    pub target: N,
    pub edge_type: GraphEdgeType,
}

impl<N> GraphEdge<N> {
    pub fn missing(target: N) -> Self {
        Self {
            target,
            edge_type: GraphEdgeType::Missing,
        }
    }

    pub fn direct(target: N) -> Self {
        Self {
            target,
            edge_type: GraphEdgeType::Direct,
        }
    }

    pub fn indirect(target: N) -> Self {
        Self {
            target,
            edge_type: GraphEdgeType::Indirect,
        }
    }

    pub fn map<M>(self, f: impl FnOnce(N) -> M) -> GraphEdge<M> {
        GraphEdge {
            target: f(self.target),
            edge_type: self.edge_type,
        }
    }

    pub fn is_missing(&self) -> bool {
        self.edge_type == GraphEdgeType::Missing
    }

    pub fn is_direct(&self) -> bool {
        self.edge_type == GraphEdgeType::Direct
    }

    pub fn is_indirect(&self) -> bool {
        self.edge_type == GraphEdgeType::Indirect
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy, Hash)]
pub enum GraphEdgeType {
    Missing,
    Direct,
    Indirect,
}

fn reachable_targets<N>(edges: &[GraphEdge<N>]) -> impl DoubleEndedIterator<Item = &N> {
    edges
        .iter()
        .filter(|edge| !edge.is_missing())
        .map(|edge| &edge.target)
}

pub fn reverse_graph<N, ID: Clone + Eq + Hash, E>(
    input: impl Iterator<Item = Result<GraphNode<N, ID>, E>>,
    as_id: impl Fn(&N) -> &ID,
) -> Result<Vec<GraphNode<N, ID>>, E> {
    let mut entries = vec![];
    let mut reverse_edges: HashMap<ID, Vec<GraphEdge<ID>>> = HashMap::new();
    for item in input {
        let (node, edges) = item?;
        for GraphEdge { target, edge_type } in edges {
            reverse_edges.entry(target).or_default().push(GraphEdge {
                target: as_id(&node).clone(),
                edge_type,
            });
        }
        entries.push(node);
    }

    let mut items = vec![];
    for node in entries.into_iter().rev() {
        let edges = reverse_edges.remove(as_id(&node)).unwrap_or_default();
        items.push((node, edges));
    }
    Ok(items)
}

#[derive(Clone, Debug)]
pub struct TopoGroupedGraphIterator<N, ID, I, F> {
    input_iter: I,
    as_id: F,
    nodes: HashMap<ID, TopoGroupedGraphNode<N, ID>>,
    emittable_ids: Vec<ID>,
    new_head_ids: VecDeque<ID>,
    blocked_ids: HashSet<ID>,
}

#[derive(Clone, Debug)]
struct TopoGroupedGraphNode<N, ID> {
    child_ids: HashSet<ID>,
    item: Option<GraphNode<N, ID>>,
}

impl<N, ID> Default for TopoGroupedGraphNode<N, ID> {
    fn default() -> Self {
        Self {
            child_ids: Default::default(),
            item: None,
        }
    }
}

impl<N, ID, E, I, F> TopoGroupedGraphIterator<N, ID, I, F>
where
    ID: Clone + Hash + Eq,
    I: Iterator<Item = Result<GraphNode<N, ID>, E>>,
    F: Fn(&N) -> &ID,
{
    pub fn new(input_iter: I, as_id: F) -> Self {
        Self {
            input_iter,
            as_id,
            nodes: HashMap::new(),
            emittable_ids: Vec::new(),
            new_head_ids: VecDeque::new(),
            blocked_ids: HashSet::new(),
        }
    }

    pub fn prioritize_branch(&mut self, id: ID) {
        self.nodes.entry(id.clone()).or_default();
        self.new_head_ids.push_back(id);
    }

    fn populate_one(&mut self) -> Result<Option<()>, E> {
        let item = match self.input_iter.next() {
            Some(Ok(item)) => item,
            Some(Err(err)) => return Err(err),
            None => return Ok(None),
        };
        let (data, edges) = &item;
        let current_id = (self.as_id)(data);

        for parent_id in reachable_targets(edges) {
            let parent_node = self.nodes.entry(parent_id.clone()).or_default();
            parent_node.child_ids.insert(current_id.clone());
        }

        if let Some(current_node) = self.nodes.get_mut(current_id) {
            assert!(current_node.item.is_none());
            current_node.item = Some(item);
        } else {
            let current_id = current_id.clone();
            let current_node = TopoGroupedGraphNode {
                item: Some(item),
                ..Default::default()
            };
            self.nodes.insert(current_id.clone(), current_node);
            self.new_head_ids.push_back(current_id);
        }

        Ok(Some(()))
    }

    fn flush_new_head(&mut self) {
        assert!(!self.new_head_ids.is_empty());
        if self.blocked_ids.is_empty() || self.new_head_ids.len() <= 1 {
            let new_head_id = self.new_head_ids.pop_front().unwrap();
            self.emittable_ids.push(new_head_id);
            self.blocked_ids.clear();
            return;
        }

        let mut to_visit: Vec<&ID> = self
            .blocked_ids
            .iter()
            .map(|id| {
                let (id, _) = self.nodes.get_key_value(id).unwrap();
                id
            })
            .collect();
        let mut visited: HashSet<&ID> = to_visit.iter().copied().collect();
        while let Some(id) = to_visit.pop() {
            let node = self.nodes.get(id).unwrap();
            to_visit.extend(node.child_ids.iter().filter(|id| visited.insert(id)));
        }

        let index = self
            .new_head_ids
            .iter()
            .position(|id| visited.contains(id))
            .expect("blocking head should exist");
        let new_head_id = self.new_head_ids.remove(index).unwrap();

        to_visit.push(&new_head_id);
        visited.remove(&new_head_id);
        while let Some(id) = to_visit.pop() {
            let node = self.nodes.get(id).unwrap();
            if let Some((_, edges)) = &node.item {
                to_visit.extend(reachable_targets(edges).filter(|id| visited.remove(id)));
            }
        }
        self.blocked_ids.retain(|id| visited.contains(id));
        self.emittable_ids.push(new_head_id);
    }

    fn next_node(&mut self) -> Result<Option<GraphNode<N, ID>>, E> {
        loop {
            if let Some(current_id) = self.emittable_ids.last() {
                let Some(current_node) = self.nodes.get_mut(current_id) else {
                    self.emittable_ids.pop().unwrap();
                    continue;
                };
                if !current_node.child_ids.is_empty() {
                    let current_id = self.emittable_ids.pop().unwrap();
                    self.blocked_ids.insert(current_id);
                    continue;
                }
                let Some(item) = current_node.item.take() else {
                    self.populate_one()?
                        .expect("parent or prioritized node should exist");
                    continue;
                };
                let current_id = self.emittable_ids.pop().unwrap();
                self.nodes.remove(&current_id).unwrap();
                let (_, edges) = &item;
                for parent_id in reachable_targets(edges) {
                    let parent_node = self.nodes.get_mut(parent_id).unwrap();
                    parent_node.child_ids.remove(&current_id);
                    if parent_node.child_ids.is_empty() {
                        let reusable_id = self.blocked_ids.take(parent_id);
                        let parent_id = reusable_id.unwrap_or_else(|| parent_id.clone());
                        self.emittable_ids.push(parent_id);
                    } else {
                        self.blocked_ids.insert(parent_id.clone());
                    }
                }
                return Ok(Some(item));
            } else if !self.new_head_ids.is_empty() {
                self.flush_new_head();
            } else if self.populate_one()?.is_none() {
                return Ok(None);
            }
        }
    }
}

impl<N, ID, E, I, F> Iterator for TopoGroupedGraphIterator<N, ID, I, F>
where
    ID: Clone + Hash + Eq,
    I: Iterator<Item = Result<GraphNode<N, ID>, E>>,
    F: Fn(&N) -> &ID,
{
    type Item = Result<GraphNode<N, ID>, E>;

    fn next(&mut self) -> Option<Self::Item> {
        match self.next_node() {
            Ok(Some(node)) => Some(Ok(node)),
            Ok(None) => {
                assert!(self.nodes.is_empty(), "all nodes should have been emitted");
                None
            }
            Err(err) => Some(Err(err)),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;

    use super::*;

    type TopoGrouped<N, I> = TopoGroupedGraphIterator<N, N, I, fn(&N) -> &N>;

    fn topo_grouped<I, E>(graph_iter: I) -> TopoGrouped<char, I::IntoIter>
    where
        I: IntoIterator<Item = Result<GraphNode<char>, E>>,
    {
        TopoGroupedGraphIterator::new(graph_iter.into_iter(), |c| c)
    }

    #[test]
    fn reverse_graph_preserves_reverse_edges() {
        let graph: [Result<GraphNode<char>, Infallible>; 4] = [
            Ok(('D', vec![GraphEdge::direct('C'), GraphEdge::indirect('B')])),
            Ok(('C', vec![GraphEdge::direct('A')])),
            Ok(('B', vec![GraphEdge::missing('X')])),
            Ok(('A', vec![])),
        ];

        let reversed = reverse_graph(graph.into_iter(), |c| c).unwrap();
        assert_eq!(reversed[0].0, 'A');
        assert_eq!(reversed[0].1, vec![GraphEdge::direct('C')]);
        assert_eq!(reversed[1].0, 'B');
        assert_eq!(reversed[1].1, vec![GraphEdge::indirect('D')]);
    }

    #[test]
    fn topo_grouped_prefers_emitting_branch_before_side_branch() {
        let graph = [
            ('E', vec![GraphEdge::direct('B')]),
            ('D', vec![GraphEdge::direct('A')]),
            ('C', vec![GraphEdge::direct('B')]),
            ('B', vec![GraphEdge::direct('A')]),
            ('A', vec![]),
        ]
        .map(Ok::<_, Infallible>);

        let order: Vec<char> = topo_grouped(graph).map(|item| item.unwrap().0).collect();
        assert_eq!(order, vec!['E', 'C', 'B', 'D', 'A']);
    }
}
