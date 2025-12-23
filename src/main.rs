use std::collections::HashSet;
use std::hash::Hash;
use uuid::Uuid;

/// A State-based Observed-Remove Set (OR-Set).
/// 
/// T: The type of element stored in the set. Must be Clone, Eq, and Hash.
#[derive(Debug, Clone)]
pub struct ORSet<T> {
    // Stores (element, unique_tag)
    add_set: HashSet<(T, Uuid)>,
    // Stores (element, unique_tag) which act as "tombstones"
    remove_set: HashSet<(T, Uuid)>,
}

impl<T> ORSet<T>
where
    T: Clone + Eq + Hash,
{
    /// Creates a new, empty ORSet.
    pub fn new() -> Self {
        Self {
            add_set: HashSet::new(),
            remove_set: HashSet::new(),
        }
    }

    /// Adds an element to the set.
    /// Generates a unique ID for this specific addition to distinguish it
    /// from other concurrent additions of the same element.
    pub fn add(&mut self, element: T) {
        let id = Uuid::new_v4();
        self.add_set.insert((element, id));
    }

    /// Removes an element from the set.
    /// This follows "Observed-Remove" semantics: we only remove the versions
    /// of the element that we can currently see.
    pub fn remove(&mut self, element: &T) {
        // Find all pairs (e, id) in add_set where e == element
        // We collect them first to avoid borrowing issues while mutating
        let observed_instances: Vec<(T, Uuid)> = self.add_set
            .iter()
            .filter(|(e, _)| e == element)
            .cloned()
            .collect();

        // Add these specific instances to the remove_set (tombstones)
        for instance in observed_instances {
            self.remove_set.insert(instance);
        }
    }

    /// Checks if the set contains the element.
    /// An element exists if there is at least one version of it in the add_set
    /// that is NOT in the remove_set.
    pub fn contains(&self, element: &T) -> bool {
        self.add_set.iter().any(|(e, id)| {
            e == element && !self.remove_set.contains(&(e.clone(), *id))
        })
    }

    /// Merges another ORSet into this one.
    /// The state becomes the union of both add_sets and remove_sets.
    /// This is commutative, associative, and idempotent.
    pub fn merge(&mut self, other: ORSet<T>) {
        self.add_set.extend(other.add_set);
        self.remove_set.extend(other.remove_set);
    }

    /// Returns a vector of all current elements in the set.
    pub fn elements(&self) -> Vec<T> {
        self.add_set
            .iter()
            .filter(|(e, id)| !self.remove_set.contains(&(e.clone(), *id)))
            .map(|(e, _)| e.clone())
            .collect::<HashSet<_>>() // Deduplicate elements with multiple active IDs
            .into_iter()
            .collect()
    }
}

fn main() {
    // 1. Replica A adds "Rust"
    let mut replica_a = ORSet::new();
    replica_a.add("Rust");

    // 2. Clone to simulate network sync (Replica B gets A's state)
    let mut replica_b = replica_a.clone();

    // 3. CONCURRENT OPERATIONS
    // Replica A removes "Rust"
    replica_a.remove(&"Rust");
    
    // Replica B adds "Rust" again (concurrently!)
    // This generates a NEW unique ID for "Rust" on Replica B
    replica_b.add("Rust"); 

    // 4. Verify Local States
    assert!(!replica_a.contains(&"Rust")); // A sees it removed
    assert!(replica_b.contains(&"Rust"));  // B sees it present

    // 5. MERGE (Sync A and B)
    replica_a.merge(replica_b);

    // 6. Result: "Add Wins"
    // The "Rust" added by B has a different UUID than the one removed by A.
    // Therefore, the new addition survives the merge.
    println!("Does 'Rust' exist after merge? {}", replica_a.contains(&"Rust"));
    
    // Output: true
}